//! Extension facts must describe the gem that runs, not just a typed name.

#[path = "support/scratch.rs"]
mod scratch;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use roundhouse::analyze::{diagnose, Analyzer};
use roundhouse::diagnostic::{DiagnosticKind, Severity};
use roundhouse::ingest::ingest_app_from_tree;
use roundhouse::project::{self, BuildTarget};
use roundhouse::App;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = scratch::dir(&format!("roundhouse-extension-gems-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        Self(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(lock: &str, extension: &str, rbi: Option<(&str, &str)>, source: &str) -> App {
    let mut files: HashMap<PathBuf, Vec<u8>> = [
        ("roundhouse.yml", "extensions: [config/rh]\n"),
        ("config/rh/gems.yml", extension),
        ("Gemfile.lock", lock),
        ("app/models/report.rb", source),
    ].into_iter().map(|(path, text)| (path.into(), text.as_bytes().to_vec())).collect();
    if let Some((path, text)) = rbi {
        files.insert(path.into(), text.as_bytes().to_vec());
    }
    let mut app = ingest_app_from_tree(files).expect("ingest extension app");
    Analyzer::new(&app).analyze(&mut app);
    app
}

fn emit(app: &App, target: BuildTarget, root: &Path) {
    let files = project::target_files(app, Path::new("."), target).expect("emit extension app");
    project::write_to_dir(&files, root).unwrap();
}

fn ruby(root: &Path, home: &Path, script: &str) -> Output {
    Command::new("ruby").arg("-e").arg(script).current_dir(root)
        .env("GEM_HOME", home).env("GEM_PATH", home)
        .env_remove("BUNDLE_GEMFILE").env_remove("RUBYOPT").env_remove("RUBYLIB")
        .output().expect("execute emitted Ruby")
}

fn success(output: Output) -> String {
    assert!(output.status.success(), "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

const ENGINE_LOCK: &str = "GEM\n  specs:\n    widget-engine (1.0)\n\nDEPENDENCIES\n  widget-engine\n";
const REFUSED: &str = "rails_dependent:\n  - {gem: widget-engine, why: requires the Rails framework}\n";
const ENGINE_RBI: &str = "module Vendor\n  class RemoteClient\n    TOKEN = T.let(T.unsafe(nil), String)\n    sig { returns(String) }\n    def self.label; end\n  end\nend\n";

#[test]
fn adding_an_rbi_does_not_remove_a_rails_dependent_refusal() {
    let rbi = "module WidgetEngine\n  class Client\n    sig { returns(String) }\n    def self.label; end\n  end\nend\n";
    for declaration in [None, Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", rbi))] {
        let app = app(ENGINE_LOCK, REFUSED, declaration,
            "class Report\n  def self.value\n    WidgetEngine::Client.label\n  end\nend\n");
        assert!(diagnose(&app).iter().any(|diagnostic| matches!(&diagnostic.kind,
            DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "gem_requires_rails")));
        assert!(project::target_files(&app, Path::new("."), BuildTarget::Ruby).is_err());
    }
}

#[test]
fn rbi_classes_and_values_cannot_bypass_the_owning_gem_refusal() {
    for expression in ["Vendor::RemoteClient.label", "Vendor::RemoteClient::TOKEN"] {
        let source = format!("class Report\n  def self.value\n    {expression}\n  end\nend\n");
        let app = app(ENGINE_LOCK, REFUSED,
            Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", ENGINE_RBI)), &source);
        let diagnostics = diagnose(&app);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == Severity::Error && matches!(&diagnostic.kind,
                DiagnosticKind::Unsupported { construct, detail, .. }
                    if construct.as_str() == "gem_requires_rails"
                        && detail.contains("widget-engine")
                        && detail.contains("requires the Rails framework"))
        }), "{diagnostics:#?}");
        for target in [BuildTarget::Ruby, BuildTarget::Jruby, BuildTarget::Rust] {
            assert!(project::target_files(&app, Path::new("."), target).is_err(), "{target:?}");
        }
    }
}

#[test]
fn rbi_refusal_covers_inheritance_but_not_an_app_owned_namesake() {
    let inherited = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", ENGINE_RBI)),
        "class Report < Vendor::RemoteClient\nend\n");
    assert!(diagnose(&inherited).iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "gem_requires_rails")));

    let owned = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", ENGINE_RBI)),
        "module Vendor\n  class RemoteClient\n    def self.label\n      'owned by the app'\n    end\n  end\nend\nclass Report\n  def self.value\n    Vendor::RemoteClient.label\n  end\nend\n");
    assert!(!diagnose(&owned).iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "gem_requires_rails")));
}

const TELEMETRY_LOCK: &str = "GEM\n  specs:\n    opentelemetry-api (1.0)\n\nDEPENDENCIES\n  opentelemetry-api\n";
const TELEMETRY_RBI: &str = "module TelemetryProbe\n  sig { returns(String) }\n  def self.label; end\nend\n";
const TELEMETRY_RBI_PATH: &str = "sorbet/rbi/gems/opentelemetry-api@1.0.rbi";

#[test]
fn extension_facts_select_infrastructure_rbis_without_leaking_to_another_app() {
    let source = "class ReportController < ApplicationController\n  def show\n    @value = TelemetryProbe.label.not_a_string_method\n  end\nend\n";
    let build = |extension: &str| {
        let files = [
            ("roundhouse.yml", "extensions: [config/rh]\n"),
            ("config/rh/gems.yml", extension),
            ("Gemfile.lock", TELEMETRY_LOCK),
            (TELEMETRY_RBI_PATH, TELEMETRY_RBI),
            ("app/controllers/application_controller.rb", "class ApplicationController < ActionController::Base\nend\n"),
            ("app/controllers/report_controller.rb", source),
            ("config/routes.rb", "Rails.application.routes.draw { get '/report', to: 'report#show' }\n"),
        ];
        let tree = files.into_iter().map(|(path, text)| (PathBuf::from(path), text.as_bytes().to_vec())).collect();
        let mut app = ingest_app_from_tree(tree).unwrap();
        Analyzer::new(&app).analyze(&mut app);
        app
    };
    let extended = build("runtime_gems:\n  - {constant: TelemetryProbe, gem: opentelemetry-api}\n");
    let bare = build("{}\n");
    let typed = diagnose(&extended);
    assert!(typed.iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::SendDispatchFailed { method, recv_ty }
            if method.as_str() == "not_a_string_method" && *recv_ty == roundhouse::Ty::Str)), "{typed:#?}");
    assert!(!diagnose(&bare).iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::SendDispatchFailed { method, .. } if method.as_str() == "not_a_string_method")));
    // Reanalyzing the first app must not use the second app's facts.
    let mut extended = extended;
    Analyzer::new(&extended).analyze(&mut extended);
    assert!(diagnose(&extended).iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::SendDispatchFailed { method, .. } if method.as_str() == "not_a_string_method")));
}

#[test]
fn a_lock_gated_rbi_has_a_native_runtime_not_a_strict_target_runtime() {
    let app = app(TELEMETRY_LOCK,
        "lock_gated_requires:\n  - {require: telemetry_probe, gem: opentelemetry-api}\n",
        Some((TELEMETRY_RBI_PATH, TELEMETRY_RBI)),
        "class Report\n  def self.value\n    TelemetryProbe.label\n  end\nend\n");
    assert!(!diagnose(&app).iter().any(|diagnostic| diagnostic.severity == Severity::Error));
    assert!(project::target_files(&app, Path::new("."), BuildTarget::Spinel).is_err());
    for target in [BuildTarget::Ruby, BuildTarget::Jruby] {
        assert!(project::target_files(&app, Path::new("."), target).is_ok());
    }
}

fn git(directory: &Path, args: &[&str]) -> String {
    let output = Command::new("git").args(args).current_dir(directory)
        .env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE")
        .output().expect("run local Git fixture");
    success(output).trim().to_string()
}

fn git_fixture(scratch: &Scratch) -> (String, String, PathBuf) {
    scratch.write("addon-source/lib/rh_addon.rb", "module RhAddon\n  def self.label\n    'locked Git implementation'\n  end\nend\n");
    let addon = scratch.0.join("addon-source");
    git(&addon, &["init", "-q"]);
    git(&addon, &["add", "."]);
    git(&addon, &["-c", "user.name=Roundhouse tests", "-c", "user.email=roundhouse-tests@example.invalid", "commit", "-qm", "submodule fixture"]);
    scratch.write("repository/components/payments/widgets/rh-widgets.gemspec", "Gem::Specification.new do |spec|\n  spec.name = 'rh-widgets'\n  spec.version = '1.0'\n  spec.summary = 'Git fixture'\n  spec.authors = ['Roundhouse tests']\n  spec.files = ['lib/rh_widgets.rb']\n  spec.require_paths = ['lib']\n  spec.add_runtime_dependency 'rh-addon', '= 1.0'\nend\n");
    scratch.write("repository/components/payments/widgets/rh-addon.gemspec", "Gem::Specification.new do |spec|\n  spec.name = 'rh-addon'\n  spec.version = '1.0'\n  spec.summary = 'Git dependency fixture'\n  spec.authors = ['Roundhouse tests']\n  spec.files = ['vendor/addon/lib/rh_addon.rb']\n  spec.require_paths = ['vendor/addon/lib']\nend\n");
    scratch.write("repository/components/payments/widgets/lib/rh_widgets.rb", "require 'rh_addon'\nmodule RhWidget\n  def self.label\n    RhAddon.label\n  end\nend\n");
    let repository = scratch.0.join("repository");
    git(&repository, &["init", "-q"]);
    git(&repository, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", addon.to_str().unwrap(), "components/payments/widgets/vendor/addon"]);
    git(&repository, &["add", "."]);
    git(&repository, &["-c", "user.name=Roundhouse tests", "-c", "user.email=roundhouse-tests@example.invalid", "commit", "-qm", "fixture"]);
    let revision = git(&repository, &["rev-parse", "HEAD"]);
    let checkout = scratch.0.join("home/bundler/gems").join(format!("repository-{}", &revision[..12]));
    std::fs::create_dir_all(checkout.parent().unwrap()).unwrap();
    git(&scratch.0, &["-c", "protocol.file.allow=always", "clone", "--recurse-submodules", "-q", repository.to_str().unwrap(), checkout.to_str().unwrap()]);
    let lock = format!("GIT\n  remote: {}\n  revision: {revision}\n  glob: components/payments/widgets/*.gemspec\n  submodules: true\n  specs:\n    rh-addon (1.0)\n    rh-widgets (1.0)\n      rh-addon (= 1.0)\n\nDEPENDENCIES\n  rh-widgets!\n", repository.display());
    (lock, revision, checkout)
}

#[test]
fn ruby_family_gems_use_the_locked_git_source_and_execute_its_code() {
    for gated in [false, true] {
        let scratch = Scratch::new();
        let (lock, revision, _) = git_fixture(&scratch);
        let extension = if gated {
            "lock_gated_requires:\n  - {require: rh_widgets, gem: rh-widgets}\n"
        } else {
            "runtime_gems:\n  - {constant: RhWidget, gem: rh-widgets}\n"
        };
        let app = app(&lock, extension,
            Some(("sorbet/rbi/gems/rh-widgets@1.0.rbi", "module RhWidget\n  sig { returns(String) }\n  def self.label; end\nend\n")),
            "class Report\n  def self.value\n    RhWidget.label\n  end\nend\n");
        assert!(!diagnose(&app).iter().any(|diagnostic| diagnostic.severity == Severity::Error));
        for target in [BuildTarget::Ruby, BuildTarget::Jruby] {
            let output = scratch.0.join(target.as_str());
            emit(&app, target, &output);
            let source = success(ruby(&output, &scratch.0.join("home"),
                "require 'bundler'\ndependency = Bundler::Dsl.evaluate('Gemfile', nil, {}).dependencies.find { |entry| entry.name == 'rh-widgets' }\nsource = dependency.source\nprint [source.uri, source.options.fetch('ref'), source.options.fetch('glob'), source.options.fetch('submodules')].join(\"\\n\")\n"));
            assert_eq!(source, format!("{}\n{revision}\ncomponents/payments/widgets/*.gemspec\ntrue", scratch.0.join("repository").display()));
            let explicit_require = if gated { "" } else { "require 'rh_widgets'\n" };
            let script = format!("require_relative 'runtime/gem_facades'\n{explicit_require}require_relative 'app/models/report'\nprint Report.value\n");
            assert_eq!(success(ruby(&output, &scratch.0.join("home"), &script)), "locked Git implementation");
        }
    }
}

fn published_fixture(scratch: &Scratch) {
    scratch.write("home/specifications/rh-widgets-1.0.gemspec", "Gem::Specification.new do |spec|\n  spec.name = 'rh-widgets'\n  spec.version = '1.0'\n  spec.summary = 'Published fixture'\n  spec.authors = ['Roundhouse tests']\n  spec.require_paths = ['lib']\nend\n");
    scratch.write("home/gems/rh-widgets-1.0/lib/rh_widgets.rb", "module RhWidget\n  def self.label\n    'wrong published implementation'\n  end\nend\n");
}

#[test]
fn a_missing_git_checkout_never_falls_back_to_a_published_gem() {
    let scratch = Scratch::new();
    let (lock, revision, checkout) = git_fixture(&scratch);
    std::fs::remove_dir_all(checkout).unwrap();
    published_fixture(&scratch);
    let app = app(&lock, "lock_gated_requires:\n  - {require: rh_widgets, gem: rh-widgets}\n", None,
        "class Report\nend\n");
    let output = scratch.0.join("output");
    emit(&app, BuildTarget::Ruby, &output);
    let result = ruby(&output, &scratch.0.join("home"), "require_relative 'runtime/gem_facades'\nprint RhWidget.label\n");
    assert!(!result.status.success());
    assert!(!String::from_utf8_lossy(&result.stdout).contains("wrong published implementation"));
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains(scratch.0.join("repository").to_str().unwrap()) && stderr.contains(&revision), "{stderr}");
}

#[test]
fn an_activated_published_gem_cannot_replace_the_locked_git_source() {
    let scratch = Scratch::new();
    let (lock, revision, _) = git_fixture(&scratch);
    published_fixture(&scratch);
    let app = app(&lock, "lock_gated_requires:\n  - {require: rh_widgets, gem: rh-widgets}\n", None,
        "class Report\nend\n");
    let output = scratch.0.join("output");
    emit(&app, BuildTarget::Ruby, &output);
    let result = ruby(&output, &scratch.0.join("home"),
        "require 'rh_widgets'\nrequire_relative 'runtime/gem_facades'\nprint RhWidget.label\n");
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("rh-widgets") && stderr.contains(&revision), "{stderr}");
}

#[test]
fn incomplete_git_metadata_is_an_explicit_emission_error() {
    for metadata in ["  remote: https://example.invalid/widgets.git\n", "  revision: abc123\n"] {
        let lock = format!("GIT\n{metadata}  specs:\n    rh-widgets (1.0)\n\nDEPENDENCIES\n  rh-widgets!\n");
        let app = app(&lock, "runtime_gems:\n  - {constant: RhWidget, gem: rh-widgets}\n", None,
            "class Report\n  def self.value\n    RhWidget.label\n  end\nend\n");
        for target in [BuildTarget::Ruby, BuildTarget::Jruby] {
            let error = project::target_files(&app, Path::new("."), target).expect_err("incomplete Git source must not become a published gem");
            assert!(error.contains("rh-widgets"), "{error}");
        }
    }
}

#[test]
fn optional_missing_features_are_quiet_but_partial_loads_report_the_dependency() {
    let scratch = Scratch::new();
    std::fs::create_dir_all(scratch.0.join("home")).unwrap();
    scratch.write("broken/rh_optional.rb", "require 'rh_missing_internal_dependency'\n");
    let app = app("GEM\n  specs:\n    rh-optional (1.0)\n\nDEPENDENCIES\n  rh-optional\n",
        "lock_gated_requires:\n  - {require: rh_optional, gem: rh-optional}\n", None, "class Report\nend\n");
    for target in [BuildTarget::Ruby, BuildTarget::Jruby] {
        let output = scratch.0.join(target.as_str());
        emit(&app, target, &output);
        let missing = ruby(&output, &scratch.0.join("home"), "require_relative 'runtime/gem_facades'\nprint 'boot continued'\n");
        assert!(missing.stderr.is_empty(), "{}", String::from_utf8_lossy(&missing.stderr));
        assert_eq!(success(missing), "boot continued");
        let script = format!("$LOAD_PATH.unshift({:?})\nrequire_relative 'runtime/gem_facades'\nprint 'boot continued'\n", scratch.0.join("broken").to_str().unwrap());
        let broken = ruby(&output, &scratch.0.join("home"), &script);
        let stderr = String::from_utf8_lossy(&broken.stderr);
        assert!(stderr.contains("rh_optional") && stderr.contains("rh_missing_internal_dependency"), "{stderr}");
        assert_eq!(success(broken), "boot continued");
    }
}

#[test]
fn an_rbi_that_patches_string_does_not_own_the_ruby_core_class() {
    let app = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", "class String\n  def gem_patch; end\nend\n")),
        "class Report\n  def self.value\n    String.new\n  end\nend\n");
    assert!(!diagnose(&app).iter().any(|diagnostic| diagnostic.severity == Severity::Error));
    let scratch = Scratch::new();
    let output = scratch.0.join("output");
    emit(&app, BuildTarget::Ruby, &output);
    assert_eq!(success(ruby(&output, &scratch.0.join("home"),
        "require_relative 'app/models/report'\nprint Report.value.class.name\n")), "String");
}

#[test]
fn ruby_core_exemptions_do_not_cover_gem_owned_child_constants() {
    let app = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", "class String::GemWidget\nend\n")),
        "class Report\n  def self.value\n    ::String::GemWidget.new\n  end\nend\n");
    for path in ["String", "::String"] {
        assert!(roundhouse::gems::rails_dependent_owner(&app, path).is_none(), "{path}");
    }
    for path in ["String::GemWidget", "::String::GemWidget"] {
        let owner = roundhouse::gems::rails_dependent_owner(&app, path)
            .unwrap_or_else(|| panic!("missing gem ownership for {path}"));
        assert_eq!(owner.gem, "widget-engine");
    }
    assert!(diagnose(&app).iter().any(|diagnostic| {
        diagnostic.severity == Severity::Error && matches!(&diagnostic.kind,
            DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "gem_requires_rails")
    }));
    assert!(project::target_files(&app, Path::new("."), BuildTarget::Ruby).is_err());
}

#[test]
fn app_owned_values_take_precedence_over_rbi_ownership() {
    let app = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", ENGINE_RBI)),
        "module Vendor\n  class RemoteClient\n    TOKEN = 'app value'\n  end\nend\nclass Report\n  def self.value\n    Vendor::RemoteClient::TOKEN\n  end\nend\n");
    assert!(!diagnose(&app).iter().any(|diagnostic| diagnostic.severity == Severity::Error));
    let scratch = Scratch::new();
    let output = scratch.0.join("output");
    emit(&app, BuildTarget::Ruby, &output);
    assert_eq!(success(ruby(&output, &scratch.0.join("home"),
        "Dir['app/models/**/*.rb'].sort.each { |file| require File.expand_path(file) }\nprint Report.value\n")), "app value");
}

#[test]
fn an_app_namespace_does_not_claim_a_gem_owned_child() {
    let app = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", ENGINE_RBI)),
        "module Vendor\nend\nclass Report\n  def self.value\n    Vendor::RemoteClient::TOKEN\n  end\nend\n");
    assert!(diagnose(&app).iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "gem_requires_rails")));
}

#[test]
fn an_rbi_patch_does_not_own_a_framework_class() {
    let app = app(ENGINE_LOCK, REFUSED,
        Some(("sorbet/rbi/gems/widget-engine@1.0.rbi", "class ActiveRecord::Base\n  def gem_patch; end\nend\n")),
        "class Report\n  def self.value\n    ActiveRecord::Base\n  end\nend\n");
    assert!(!diagnose(&app).iter().any(|diagnostic| diagnostic.severity == Severity::Error));
    assert!(project::target_files(&app, Path::new("."), BuildTarget::Ruby).is_ok());
}

/// A gem the app depends on that depends on railties reads as
/// `rails_dependent` from the lockfile alone. On a target whose run analyzes
/// the app, the reference is analysis's error and the target files are
/// written (`--allow-unsupported` keeps them); Roda runs no analysis, so its
/// target files refuse the reference themselves (#2280).
#[test]
fn an_inferred_rails_plugin_refuses_only_the_target_that_skips_analysis() {
    let files: HashMap<PathBuf, Vec<u8>> = [
        ("Gemfile.lock", "GEM\n  specs:\n    gadget-engine (1.0.0)\n      railties (>= 7.0)\n    railties (8.1.0)\n\nDEPENDENCIES\n  gadget-engine\n"),
        ("app/models/widget.rb", "class Widget\n  def self.token_for(id)\n    GadgetEngine::Token.find_by(id: id)\n  end\nend\n"),
    ].into_iter().map(|(path, text)| (path.into(), text.as_bytes().to_vec())).collect();
    let mut app = ingest_app_from_tree(files).expect("ingest inferred plugin app");
    Analyzer::new(&app).analyze(&mut app);
    assert!(app.extensions.rails_dependent.iter().any(|row| row.gem == "gadget-engine" && row.inferred),
        "{:?}", app.extensions.rails_dependent.iter().map(|row| &row.gem).collect::<Vec<_>>());
    assert!(diagnose(&app).iter().any(|diagnostic| matches!(&diagnostic.kind,
        DiagnosticKind::Unsupported { construct, .. } if construct.as_str() == "gem_requires_rails")));
    let message = project::target_files(&app, Path::new("."), BuildTarget::Roda)
        .expect_err("roda refuses an inferred Rails plugin's reference");
    assert!(message.contains("GadgetEngine::Token") && message.contains("gem gadget-engine it depends on railties"), "{message}");
    if let Err(message) = project::target_files(&app, Path::new("."), BuildTarget::Ruby) {
        panic!("ruby leaves the reference to analysis: {message}");
    }
}

/// The shapes Spinel's `packages/fiddle/fiddle.rb` writes: literal and computed constants, endless and block `def`s,
/// operators, keyword and block parameters, nested classes, a module-level instance variable.
const FIDDLE_PACKAGE: &str = r#"# Spinel bundled `fiddle`: the stdlib's Fiddle API in Ruby over the ffi package.
require "ffi"

module Fiddle
  VERSION = "1.1.8"
  WINDOWS = false

  class Error < StandardError; end
  class DLError < Error; end

  TYPE_SIZE_T = -5
  TYPE_VOIDP = 1
  ALIGN_VOIDP = 8

  RTLD_LAZY = FFI::Native.rtld(0)
  FFI_TYPES = {
    0 => :void, 1 => :pointer
  }

  def self.__int(v)
    return v if v.is_a?(Integer)
    raise ::TypeError, "no implicit conversion of #{v.class} into Integer"
  end

  @last_error = 0

  def self.last_error = @last_error

  class Pointer
    class Release
      def initialize(addr, func)
        @addr = addr
      end
    end

    def self.malloc(size, freefunc = nil) = new(FFI::Native.malloc(size), size, freefunc)

    def initialize(addr, size = 0, freefunc = nil)
      @addr = addr
    end

    def ==(other) = other.is_a?(Pointer) && @addr == other.to_i
    def [](off, len = nil) = FFI::Native.read_bytes(@addr + off, len)
  end

  NULL = Pointer.new(0)

  class Handle
    RTLD_LAZY = Fiddle::RTLD_LAZY

    def initialize(lib = nil, flags = RTLD_LAZY)
      @handle = FFI::Native.dlopen(lib.nil? ? "" : lib, flags)
    end

    def self.__raw(h)
      new(nil)
    end

    DEFAULT = __raw(FFI::Native.rtld(4))

    def [](name) = FFI::Native.dlsym(@handle, name)
  end

  class Function
    DEFAULT = 1

    attr_reader :abi, :name

    def initialize(ptr, args, ret_type, abi = DEFAULT, name: nil)
      @abi = abi
    end

    def call(*args) = @ffi.invoke(args, nil)
  end

  class Closure
    class BlockCaller < Closure
      def initialize(ctype, args, abi = Function::DEFAULT, &block)
        @block = block
      end
    end
  end
end
"#;

/// An app locking the C-extension gem fiddle 1.1.8 (installed, with a Tapioca RBI), and a compiler whose `fiddle`
/// package declares that version, beside the ffi object Spinel loads it with.
fn fiddle_fixture() -> Scratch {
    let test = Scratch::new();
    test.write("app/Gemfile", "gem 'fiddle', '1.1.8', require: false\n");
    test.write("app/Gemfile.lock", "GEM\n  specs:\n    fiddle (1.1.8)\n\nDEPENDENCIES\n  fiddle (= 1.1.8)\n");
    test.write("app/.bundle/config", "---\nBUNDLE_PATH: vendor/bundle\n");
    let gem = "app/vendor/bundle/ruby/3.4.0/gems/fiddle-1.1.8";
    test.write(&format!("{gem}/ext/fiddle/extconf.rb"), "require 'mkmf'\ncreate_makefile('fiddle')\n");
    test.write(&format!("{gem}/ext/fiddle/fiddle.c"), "void Init_fiddle(void) {}\n");
    test.write(&format!("{gem}/lib/fiddle.rb"), "module Fiddle\n  INSTALLED = 1\nend\n");
    test.write(&format!("{gem}/lib/fiddle/struct.rb"), "module Fiddle\n  class CStruct\n  end\nend\n");
    test.write("app/sorbet/rbi/gems/fiddle@1.1.8.rbi", "module Fiddle\n  TYPE_VOIDP = T.let(T.unsafe(nil), Integer)\nend\n");
    test.write("app/app/services/probe.rb", "class Probe\n  def self.native\n    require \"fiddle\"\n  end\n  def self.code = Fiddle::TYPE_VOIDP\n  def self.size = Fiddle::TYPE_SIZE_T\n  def self.windows = Fiddle::WINDOWS\n  def self.lazy = Fiddle::RTLD_LAZY\n  def self.handle = Fiddle::Handle::DEFAULT\n  def self.function = Fiddle::Function.new(Fiddle::Handle::DEFAULT[\"strlen\"], [Fiddle::TYPE_VOIDP], Fiddle::TYPE_SIZE_T)\n  def self.abi = Fiddle::Function::DEFAULT\n  def self.length = function.call(\"hello\")\n  def self.error = Fiddle.last_error\n  def self.align = Fiddle::ALIGN_VOIDP\nend\n");
    test.write("compiler/packages/fiddle/fiddle.rb", FIDDLE_PACKAGE);
    // A second write of a name, here in another of the package's files, leaves it untyped.
    test.write("compiler/packages/fiddle/fiddle/import.rb", "require \"fiddle\"\n\nmodule Fiddle\n  ALIGN_VOIDP = \"8\"\n\n  module Importer\n    def dlload(*libs) = @handles = libs\n  end\nend\n");
    test.write("compiler/packages/fiddle/test/fiddle_constants.rb", "module Fiddle\n  TYPE_VOIDP = \"test\"\nend\n");
    test.write("compiler/packages/ffi/sp_ffi.o", "");
    test.write("compiler/packages/ffi/ffi.rb", "module FFI\n  module Native\n  end\nend\n");
    let exe = format!("compiler/bin/spinel{}", std::env::consts::EXE_SUFFIX);
    test.write(&exe, "#!/bin/sh\nexit 1\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(test.0.join(exe), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    test
}

fn compiler(test: &Scratch) -> PathBuf {
    test.0.join(format!("compiler/bin/spinel{}", std::env::consts::EXE_SUFFIX))
}

/// The app emitted for `target` with `compiler` as `SPINEL`, permissively, with `extra` flags, at `label`.
fn fiddle_tree(test: &Scratch, target: &str, compiler: &Path, extra: &[&str], label: &str) -> PathBuf {
    let output = test.0.join(label);
    success(Command::new(env!("CARGO_BIN_EXE_roundhouse")).args(["--target", target, "--allow-unsupported"]).args(extra)
        .arg("-o").arg(&output).arg(test.0.join("app")).env("SPINEL", compiler).output().unwrap());
    output
}

/// Run `roundhouse` with `args` and `compiler` as `SPINEL`, expecting a non-zero exit whose stderr names `needle`
/// without creating `output` (when given).
fn expect_error(args: &[&str], compiler: &Path, output: Option<&Path>, needle: &str, label: &str) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_roundhouse"));
    cmd.args(args).env("SPINEL", compiler);
    if let Some(out) = output {
        cmd.arg("-o").arg(out);
    }
    let out = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{label}: expected failure, got success:\n{stderr}");
    assert!(stderr.contains(needle), "{label}: expected {needle:?} in stderr:\n{stderr}");
    if let Some(dir) = output {
        assert!(!dir.exists(), "{label}: output directory was created on error");
    }
}

fn tree_bytes(root: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut found = std::collections::BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() { dirs.push(path) } else { found.insert(path.strip_prefix(root).unwrap().to_owned(), std::fs::read(&path).unwrap()); }
        }
    }
    found
}

#[test]
fn spinel_package_option_validates_name_and_target() {
    let test = fiddle_fixture();
    let app = test.0.join("app");
    let app_str = app.to_str().unwrap();
    let comp = compiler(&test);
    expect_error(&["--target", "spinel", "--spinel-package", "nokogiri", app_str], &comp, Some(&test.0.join("unknown")), "Valid: fiddle", "unknown");
    expect_error(&["--target", "spinel", "--spinel-package=", app_str], &comp, Some(&test.0.join("empty")), "Valid: fiddle", "empty");
    expect_error(&["--target", "spinel", "--spinel-package"], &comp, None, "--spinel-package requires a package name", "missing-value");
    for (label, args) in [
        ("ruby", vec!["--target", "ruby", "--spinel-package", "fiddle", app_str]),
        ("rust", vec!["--target", "rust", "--spinel-package=fiddle", app_str]),
        ("fractal", vec!["--target", "fractal", "--spinel-package", "fiddle", app_str]),
        ("site", vec!["--site", "--spinel-package", "fiddle", app_str]),
        ("archives", vec!["--archives", "spinel", "--spinel-package", "fiddle", app_str]),
        ("no-target", vec!["--spinel-package", "fiddle", app_str]),
    ] {
        expect_error(&args, &comp, Some(&test.0.join(label)), "only meaningful with --target spinel", label);
    }
}

#[test]
fn spinel_package_errors_when_compiler_or_version_checks_fail() {
    let test = fiddle_fixture();
    let app = test.0.join("app");
    let app_str = app.to_str().unwrap();
    let comp = compiler(&test);
    let fail = |label: &str, bin: &Path, needle: &str| {
        expect_error(&["--target", "spinel", "--allow-unsupported", "--spinel-package", "fiddle", app_str], bin, Some(&test.0.join(label)), needle, label);
    };
    fail("absent", &test.0.join("absent"), "not an executable file");
    for (label, version, needle) in [
        ("older", r#"VERSION = "1.1.7""#, "Spinel ships `fiddle` 1.1.7, but Gemfile.lock locks 1.1.8"),
        ("computed", "VERSION = FFI::VERSION", "single string literal `Fiddle::VERSION`"),
        ("missing-version", "", "single string literal `Fiddle::VERSION`"),
        ("twice", "VERSION = \"1.1.8\"\n  VERSION = \"1.1.8\"", "single string literal `Fiddle::VERSION`"),
    ] {
        test.write("compiler/packages/fiddle/fiddle.rb", &FIDDLE_PACKAGE.replacen(r#"VERSION = "1.1.8""#, version, 1));
        fail(label, &comp, needle);
    }
    test.write("compiler/packages/fiddle/fiddle.rb", FIDDLE_PACKAGE);
    // Strict mode also fails with the compiler error, not a silent fallback.
    expect_error(&["--target", "spinel", "--spinel-package", "fiddle", app_str], &test.0.join("absent"), Some(&test.0.join("strict-absent")), "not an executable file", "strict-absent");
    // Spinel loads the package only beside its native layer, which a build without libffi lacks.
    std::fs::remove_file(test.0.join("compiler/packages/ffi/sp_ffi.o")).unwrap();
    fail("no-libffi", &comp, "missing package object `packages/ffi/sp_ffi.o`");
    test.write("compiler/packages/ffi/sp_ffi.o", "");
    // A lockfile naming another version fails even if that older gem is not installed locally.
    test.write("app/Gemfile.lock", "GEM\n  specs:\n    fiddle (1.1.7)\n\nDEPENDENCIES\n  fiddle (= 1.1.7)\n");
    fail("locked-older", &comp, "Spinel ships `fiddle` 1.1.8, but Gemfile.lock locks 1.1.7");
    test.write("app/Gemfile.lock", "GEM\n  specs:\n    fiddle (1.1.8)\n\nDEPENDENCIES\n  fiddle (= 1.1.8)\n");
    // Compiler without the package fails naming the missing package.
    std::fs::remove_file(test.0.join("compiler/packages/fiddle/fiddle.rb")).unwrap();
    fail("no-package", &comp, "does not ship package `fiddle`");
}

#[test]
fn spinel_package_checks_compiler_search_permissions_shadows_and_dependencies() {
    let test = fiddle_fixture();
    let app = test.0.join("app");
    let app_str = app.to_str().unwrap();
    let comp = compiler(&test);
    let fail = |label: &str, needle: &str| {
        expect_error(&["--target", "spinel", "--allow-unsupported", "--spinel-package", "fiddle", app_str], &comp, Some(&test.0.join(label)), needle, label);
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path, mode: u32| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        // The first `spinel` on PATH the user may execute is the compiler a build runs.
        let decoy = test.0.join("decoy");
        std::fs::create_dir_all(&decoy).unwrap();
        std::fs::copy(&comp, decoy.join("spinel")).unwrap();
        mode(&decoy.join("spinel"), 0o644);
        let rest = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect::<Vec<_>>();
        let path = std::env::join_paths([decoy, test.0.join("compiler/bin")].into_iter().chain(rest)).unwrap();
        success(Command::new(env!("CARGO_BIN_EXE_roundhouse"))
            .args(["--target", "spinel", "--allow-unsupported", "--spinel-package", "fiddle", "-o"])
            .arg(test.0.join("on-path")).arg(&app).env_remove("SPINEL").env("PATH", path).output().unwrap());
        assert!(!test.0.join("on-path/vendor/cext/fiddle").exists());
        mode(&comp, 0o644);
        fail("unexecutable", "not an executable file");
        mode(&comp, 0o755);
        // Every package file is read, and every directory listed, before anything is replaced. A process that can read past
        // the mode (CAP_DAC_OVERRIDE, root) has nothing unreadable, so it skips the case. The guard restores the mode even
        // when the assertion fails, so the scratch directory stays removable.
        struct Restore<'a>(&'a Path, u32);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(self.0, std::fs::Permissions::from_mode(self.1));
            }
        }
        let (import, dir) = (test.0.join("compiler/packages/fiddle/fiddle/import.rb"), test.0.join("compiler/packages/fiddle/fiddle"));
        for (label, path, restricted, open, blocked, needle) in [
            ("unreadable", &import, 0o000, 0o644, (|p: &Path| std::fs::read(p).is_err()) as fn(&Path) -> bool, "could not read package file"),
            ("unlistable", &dir, 0o311, 0o755, |p: &Path| std::fs::read_dir(p).is_err(), "could not list package directory"),
        ] {
            let _restore = Restore(path, open);
            mode(path, restricted);
            if blocked(path) { fail(label, needle) } else { eprintln!("skipping {label}: this process can read past mode {restricted:o}") }
        }
    }
    // Spinel searches `lib/` ahead of `packages/`, and the package's own require of ffi must resolve.
    test.write("compiler/lib/fiddle.rb", "module Fiddle\nend\n");
    fail("shadowed", "shadowed outside packages/fiddle/");
    std::fs::remove_file(test.0.join("compiler/lib/fiddle.rb")).unwrap();
    test.write("compiler/packages/fiddle/fiddle/import.rb", "require ENV['X']\n");
    fail("computed-require", "computed require");
    test.write("compiler/packages/fiddle/fiddle/import.rb", "require \"fiddle\"\n");
    std::fs::remove_file(test.0.join("compiler/packages/ffi/ffi.rb")).unwrap();
    fail("no-ffi", "requires `ffi`, which does not resolve");
}

/// Main's tree without what carrying fiddle adds: the files under `vendor/cext/fiddle/` and the manifest block for them.
fn uncarried(main: &std::collections::BTreeMap<PathBuf, Vec<u8>>) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut tree: std::collections::BTreeMap<PathBuf, Vec<u8>> =
        main.iter().filter(|(path, _)| !path.starts_with("vendor/cext/fiddle")).map(|(path, bytes)| (path.clone(), bytes.clone())).collect();
    let manifest = String::from_utf8(tree[Path::new("spin.toml")].clone()).unwrap();
    let block = "# Gems with a C extension, carried as installed: spin builds each `ext/` through Spinel's C extension layer.\nfiddle = { path = \"vendor/cext/fiddle\" }\n";
    let kept = manifest.strip_suffix(block).map(|rest| rest.strip_suffix("\n[dependencies]\n").unwrap_or(rest)).expect("main carries fiddle");
    tree.insert(PathBuf::from("spin.toml"), kept.as_bytes().to_vec());
    tree
}

/// The strict emission's exit and diagnostics, the output directory and the emitted file count masked: the trees
/// themselves are compared whole.
fn strict_result(test: &Scratch, compiler: &Path, extra: &[&str], label: &str) -> (Option<i32>, String) {
    let output = test.0.join(label);
    let out = Command::new(env!("CARGO_BIN_EXE_roundhouse")).args(["--target", "spinel"]).args(extra).arg("-o").arg(&output)
        .arg(test.0.join("app")).env("SPINEL", compiler).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).replace(&output.display().to_string(), "OUT");
    let masked = stderr.lines().map(|line| match line.strip_prefix("roundhouse: emitted ").and_then(|rest| rest.split_once(' ')) {
        Some((_, rest)) => format!("roundhouse: emitted N {rest}"),
        None => line.to_owned(),
    });
    (out.status.code(), masked.collect::<Vec<_>>().join("\n"))
}

#[test]
fn spinel_leaves_fiddle_to_compiler_package_only_when_requested() {
    let test = fiddle_fixture();
    // A second file names Fiddle without requiring it, so main's activation rule heads it with `require "fiddle"`.
    test.write("app/app/services/layout.rb", "class Layout\n  def self.kind = Fiddle::TYPE_VOIDP\nend\n");
    let carried_absent = tree_bytes(&fiddle_tree(&test, "spinel", &test.0.join("absent"), &[], "carried-absent"));
    // Without the flag, even with a matching compiler, the tree is identical to main (carried).
    let carried_present = tree_bytes(&fiddle_tree(&test, "spinel", &compiler(&test), &[], "carried-present"));
    assert_eq!(carried_present, carried_absent);
    assert!(carried_present.keys().any(|path| path.starts_with("vendor/cext/fiddle")));
    // With the flag (space or `=` spelling, or repeated), the tree is main's minus carried fiddle.
    let tree = tree_bytes(&fiddle_tree(&test, "spinel", &compiler(&test), &["--spinel-package", "fiddle"], "package"));
    let tree_eq = tree_bytes(&fiddle_tree(&test, "spinel", &compiler(&test), &["--spinel-package=fiddle", "--spinel-package", "fiddle"], "package-eq"));
    assert_eq!(tree, uncarried(&carried_present));
    assert_eq!(tree_eq, tree);
    // Main's require at the file's head and the method's own require both stay, and load the package.
    let layout = String::from_utf8(tree[Path::new("app/models/layout.rb")].clone()).unwrap();
    assert!(layout.lines().any(|line| line == r#"require "fiddle""#), "{layout}");
    let probe = String::from_utf8(tree[Path::new("app/models/probe.rb")].clone()).unwrap();
    assert!(probe.lines().any(|line| line == r#"    require "fiddle""#), "{probe}");
    assert_eq!(
        strict_result(&test, &compiler(&test), &["--spinel-package", "fiddle"], "strict-package"),
        strict_result(&test, &compiler(&test), &[], "strict-carried"),
    );
    // Other targets stay identical without the option.
    assert_eq!(
        tree_bytes(&fiddle_tree(&test, "ruby", &compiler(&test), &[], "ruby")),
        tree_bytes(&fiddle_tree(&test, "ruby", &test.0.join("absent"), &[], "ruby-absent")),
    );
}

#[test]
fn explicit_option_ignores_gemfile_and_every_tree_is_mains_or_uncarried() {
    // Nothing is inferred from the Gemfile or app requires: without `--spinel-package`, every case matches main;
    // with `--spinel-package fiddle`, every case main carries fiddle for drops only the carried files and manifest block.
    let plain = "class Probe\n  def self.value\n    require \"fiddle\"\n    Fiddle::VERSION\n  end\nend\n";
    let cases: &[(&str, bool, &[(&str, &str)])] = &[
        ("method", true, &[]),
        ("file-top", true, &[("app/app/services/probe.rb", "require \"fiddle\"\nclass Probe\n  def self.value = Fiddle::VERSION\nend\n")]),
        ("constants-only", true, &[("app/app/services/probe.rb", plain), ("app/app/services/native_sizes.rb", "require \"fiddle\"\nclass NativeSizes\n  POINTER = Fiddle::SIZEOF_VOIDP\nend\n")]),
        ("reopened", true, &[("app/app/models/gateway.rb", "require \"fiddle\"\nclass Gateway\n  def self.first = Fiddle::VERSION\nend\n"), ("app/app/services/gateway.rb", "require \"fiddle/import\"\nclass Gateway\n  def self.after = defined?(Fiddle::Importer)\nend\n")]),
        ("guarded", true, &[("app/app/services/probe.rb", "class Probe\n  def self.value\n    require \"fiddle/struct\" if Rails.env.development?\n    defined?(Fiddle::CStruct)\n  end\n  def self.open_native\n    Fiddle.dlopen(nil)\n  end\nend\n")]),
        ("rake", true, &[("app/app/services/probe.rb", plain), ("app/lib/tasks/native_tools.rake", "namespace :native do\n  task :layout do\n    require \"fiddle/struct\"\n  end\nend\n")]),
        ("ruby-view", true, &[("app/app/services/probe.rb", plain), ("app/app/views/native/show.text.ruby", "require \"fiddle/struct\"\nFiddle::CStruct.name\n")]),
        ("bin-script", true, &[("app/app/services/probe.rb", plain), ("app/bin/native-layout", "#!/usr/bin/env ruby\nrequire \"fiddle/struct\"\nputs Fiddle::CStruct.name\n")]),
        ("self-require", true, &[("app/app/services/probe.rb", plain), ("app/config/initializers/native.rb", "self.require \"fiddle/struct\"\n")]),
        ("computed", true, &[("app/app/services/probe.rb", plain), ("app/config/initializers/native.rb", "FEATURE = \"fiddle/struct\"\nrequire FEATURE\n")]),
        ("missing-feature", true, &[("app/app/services/probe.rb", "class Probe\n  def self.value\n    require \"fiddle/struct\"\n    Fiddle::CStruct.name\n  end\nend\n")]),
        ("no-require", true, &[("app/app/services/probe.rb", "class Probe\n  def self.value = Fiddle::VERSION\nend\n")]),
        ("hash-rocket", true, &[("app/Gemfile", "gem 'fiddle', '1.1.8', :require => false\n")]),
        ("default", true, &[("app/Gemfile", "gem 'fiddle', '1.1.8'\n")]),
        ("feature", true, &[("app/Gemfile", "gem 'fiddle', '1.1.8', require: 'fiddle/import'\n")]),
        ("group", true, &[("app/Gemfile", "group :development do\n  gem 'fiddle', '1.1.8', require: false\nend\n")]),
        ("other-option", true, &[("app/Gemfile", "gem 'fiddle', '1.1.8', group: :default, require: false\n")]),
        ("eval", true, &[("app/Gemfile", "eval_gemfile 'Gemfile.native'\n"), ("app/Gemfile.native", "gem 'fiddle', '1.1.8', require: false\n")]),
        ("gems-rb", true, &[("app/gems.rb", "gem 'fiddle', '1.1.8', require: 'fiddle/import'\n")]),
        ("unused-fiddle", false, &[("app/app/services/probe.rb", "class Probe\n  def self.value = 1\nend\n")]),
    ];
    for &(label, carries, files) in cases {
        let scratch = fiddle_fixture();
        for (path, text) in files {
            scratch.write(path, text);
        }
        let main = tree_bytes(&fiddle_tree(&scratch, "spinel", &compiler(&scratch), &[], "carried"));
        let tree = tree_bytes(&fiddle_tree(&scratch, "spinel", &compiler(&scratch), &["--spinel-package", "fiddle"], label));
        assert_eq!(main.keys().any(|path| path.starts_with("vendor/cext/fiddle")), carries, "{label}: main carried mismatch");
        assert_eq!(tree, if carries { uncarried(&main) } else { main }, "{label}");
        assert_eq!(
            strict_result(&scratch, &compiler(&scratch), &["--spinel-package", "fiddle"], "strict-package"),
            strict_result(&scratch, &compiler(&scratch), &[], "strict-carried"),
            "{label}",
        );
    }
}

#[test]
fn spinel_package_keeps_model_predicates_retained_by_shaker_and_matches_mains_tree() {
    let test = fiddle_fixture();
    // Mirror Fiddle 1.1.8's own Ruby referencing `size_limit?`, `windows?` and `bound?`:
    // main's tree shaker scans carried gem Ruby and therefore keeps those model predicates.
    let gem = "app/vendor/bundle/ruby/3.4.0/gems/fiddle-1.1.8";
    test.write(&format!("{gem}/lib/fiddle/ffi_backend.rb"), "module Fiddle\n  def self.check(ptr)\n    [ptr.size_limit?, ptr.windows?, ptr.bound?]\n  end\nend\n");
    test.write("app/db/schema.rb", "ActiveRecord::Schema.define do\n  create_table \"upload_rules\", force: :cascade do |t|\n    t.integer \"size_limit\"\n    t.boolean \"windows\"\n    t.boolean \"bound\"\n    t.integer \"quota\"\n  end\nend\n");
    test.write("app/app/models/application_record.rb", "class ApplicationRecord < ActiveRecord::Base\n  self.abstract_class = true\nend\n");
    test.write("app/app/models/upload_rule.rb", "class UploadRule < ApplicationRecord\nend\n");
    test.write("app/app/services/probe.rb", "class Probe\n  def self.value\n    require \"fiddle\"\n    Fiddle.dlopen(nil)\n  end\nend\n");
    let emit_strict = |extra: &[&str], label: &str| {
        let output = test.0.join(label);
        success(Command::new(env!("CARGO_BIN_EXE_roundhouse")).args(["--target", "spinel"]).args(extra)
            .arg("-o").arg(&output).arg(test.0.join("app")).env("SPINEL", compiler(&test))
            .env_remove("ROUNDHOUSE_NO_TREESHAKE").output().unwrap());
        tree_bytes(&output)
    };
    let main = emit_strict(&[], "strict-main");
    let package = emit_strict(&["--spinel-package", "fiddle"], "strict-package");
    let main_model = String::from_utf8(main[Path::new("app/models/upload_rule.rb")].clone()).unwrap();
    let pkg_model = String::from_utf8(package[Path::new("app/models/upload_rule.rb")].clone()).unwrap();
    for pred in ["def size_limit?", "def windows?", "def bound?"] {
        assert!(main_model.contains(pred), "main should retain {pred}:\n{main_model}");
        assert!(pkg_model.contains(pred), "package should retain {pred}:\n{pkg_model}");
    }
    assert!(!main_model.contains("def quota?"), "negative control quota? should be shaken:\n{main_model}");
    assert_eq!(package, uncarried(&main));
}

#[test]
fn spinel_package_preserves_other_carried_extension_gems_and_manifest_comment() {
    let test = fiddle_fixture();
    test.write("app/Gemfile", "gem 'fiddle', '1.1.8', require: false\ngem 'tinyext', '0.1.0', require: false\n");
    test.write("app/Gemfile.lock", "GEM\n  specs:\n    fiddle (1.1.8)\n    tinyext (0.1.0)\n\nDEPENDENCIES\n  fiddle (= 1.1.8)\n  tinyext (= 0.1.0)\n");
    let other = "app/vendor/bundle/ruby/3.4.0/gems/tinyext-0.1.0";
    test.write(&format!("{other}/ext/tinyext/extconf.rb"), "require 'mkmf'\ncreate_makefile('tinyext')\n");
    test.write(&format!("{other}/ext/tinyext/tinyext.c"), "void Init_tinyext(void) {}\n");
    test.write(&format!("{other}/lib/tinyext.rb"), "module Tinyext\n  def self.ok = true\nend\n");
    test.write("app/app/services/probe.rb", "class Probe\n  def self.value\n    require \"fiddle\"\n    require \"tinyext\"\n    [Fiddle.dlopen(nil), Tinyext.ok]\n  end\nend\n");
    let main = tree_bytes(&fiddle_tree(&test, "spinel", &compiler(&test), &[], "multi-main"));
    let package = tree_bytes(&fiddle_tree(&test, "spinel", &compiler(&test), &["--spinel-package", "fiddle"], "multi-package"));
    assert!(main.keys().any(|p| p.starts_with("vendor/cext/fiddle")));
    assert!(main.keys().any(|p| p.starts_with("vendor/cext/tinyext")));
    assert!(!package.keys().any(|p| p.starts_with("vendor/cext/fiddle")));
    assert!(package.keys().any(|p| p.starts_with("vendor/cext/tinyext")));
    let mut expected: std::collections::BTreeMap<PathBuf, Vec<u8>> =
        main.iter().filter(|(p, _)| !p.starts_with("vendor/cext/fiddle")).map(|(p, b)| (p.clone(), b.clone())).collect();
    let manifest = String::from_utf8(expected[Path::new("spin.toml")].clone()).unwrap();
    let stripped = manifest.replacen("fiddle = { path = \"vendor/cext/fiddle\" }\n", "", 1);
    assert_ne!(stripped, manifest);
    assert!(stripped.contains("# Gems with a C extension, carried as installed:"));
    assert!(stripped.contains("tinyext = { path = \"vendor/cext/tinyext\" }"));
    expected.insert(PathBuf::from("spin.toml"), stripped.into_bytes());
    assert_eq!(package, expected);
}

#[test]
fn spinel_package_keeps_non_carried_files_under_vendor_cext_fiddle() {
    // 1. Review's `stock_license` shape: a Bundler `path "vendor"` source contributes `vendor/cext/fiddle/LICENSE.txt`
    //    while main carries no fiddle package. `--spinel-package fiddle` must keep the app's file byte for byte.
    let test = fiddle_fixture();
    test.write("app/Gemfile", "gem 'fiddle', '1.1.8', require: false\npath 'vendor' do\n  gem 'abbrev', '0.1.2', require: false\nend\n");
    test.write("app/Gemfile.lock", "PATH\n  remote: vendor\n  specs:\n    abbrev (0.1.2)\n\nGEM\n  specs:\n    fiddle (1.1.8)\n\nDEPENDENCIES\n  abbrev (= 0.1.2)!\n  fiddle (= 1.1.8)\n");
    test.write("app/vendor/abbrev/abbrev.gemspec", "Gem::Specification.new { |s| s.name = 'abbrev'; s.version = '0.1.2' }\n");
    test.write("app/vendor/cext/fiddle/LICENSE.txt", "Copyright (C) 1993-2013 Yukihiro Matsumoto. All rights reserved.\n");
    test.write("app/app/services/probe.rb", "class Probe\n  def self.value\n    File.read(\"vendor/cext/fiddle/LICENSE.txt\").lines.first.chomp\n  end\nend\n");
    let emit_strict = |extra: &[&str], label: &str| {
        let output = test.0.join(label);
        success(Command::new(env!("CARGO_BIN_EXE_roundhouse")).args(["--target", "spinel"]).args(extra)
            .arg("-o").arg(&output).arg(test.0.join("app")).env("SPINEL", compiler(&test)).output().unwrap());
        tree_bytes(&output)
    };
    let main = emit_strict(&[], "license-main");
    let package = emit_strict(&["--spinel-package", "fiddle"], "license-package");
    assert!(main.contains_key(Path::new("vendor/cext/fiddle/LICENSE.txt")));
    assert!(!main.contains_key(Path::new("vendor/cext/fiddle/spin.toml")));
    assert_eq!(package, main);

    // 2. Mixed case: the same app ALSO carries fiddle via `carry_extension_gems`. Only fiddle's carried files and
    //    manifest entry are removed; the app's `vendor/cext/fiddle/LICENSE.txt` stays byte for byte.
    test.write("app/app/services/probe.rb", "class Probe\n  def self.value\n    require \"fiddle\"\n    [Fiddle.dlopen(nil), File.read(\"vendor/cext/fiddle/LICENSE.txt\").lines.first.chomp]\n  end\nend\n");
    let main_mixed = emit_strict(&[], "mixed-main");
    let pkg_mixed = emit_strict(&["--spinel-package", "fiddle"], "mixed-package");
    assert!(main_mixed.contains_key(Path::new("vendor/cext/fiddle/LICENSE.txt")));
    assert!(main_mixed.contains_key(Path::new("vendor/cext/fiddle/spin.toml")));
    assert_eq!(pkg_mixed.get(Path::new("vendor/cext/fiddle/LICENSE.txt")), main_mixed.get(Path::new("vendor/cext/fiddle/LICENSE.txt")));
    assert!(!pkg_mixed.contains_key(Path::new("vendor/cext/fiddle/spin.toml")));
    assert!(!pkg_mixed.contains_key(Path::new("vendor/cext/fiddle/fiddle.rb")));
    let mut expected = uncarried(&main_mixed);
    expected.insert(PathBuf::from("vendor/cext/fiddle/LICENSE.txt"), main_mixed[Path::new("vendor/cext/fiddle/LICENSE.txt")].clone());
    assert_eq!(pkg_mixed, expected);
}
