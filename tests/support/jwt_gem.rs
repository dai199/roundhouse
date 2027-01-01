//! jwt compiled from its installed source, and what the gem itself answers to the same forms (`tests/jwt_forms.rb`).

use super::emit_and_run;

pub const V2: &str = "2.10.3";
pub const V3: &str = "3.3.1";
pub const ASSERTIONS: &str = "JwtForms.new.run\n";

/// real-blog with jwt `version` in its bundle and `model` beside its models.
pub fn app_with(version: &str, path: &str, model: &str) -> emit_and_run::Overlay {
    let fixture = roundhouse::fixtures::real_blog();
    let gemfile = std::fs::read_to_string(fixture.join("Gemfile")).unwrap() + "gem \"jwt\"\n";
    let out = std::process::Command::new("ruby")
        .args(["-e", &format!("print Gem::Specification.find_by_name('jwt', '{version}').gem_dir")])
        .output()
        .expect("spawn ruby");
    assert!(out.status.success(), "jwt {version} is not installed: {}", String::from_utf8_lossy(&out.stderr));
    let gem = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).into_owned());
    let mut overlay = emit_and_run::real_blog()
        .write("Gemfile", &gemfile)
        .edit("Gemfile.lock", "\n\nPLATFORMS", &format!("\n    jwt ({version})\n      base64\n\nPLATFORMS"))
        .edit("Gemfile.lock", "DEPENDENCIES\n", "DEPENDENCIES\n  jwt\n")
        .write(".bundle/config", "---\nBUNDLE_PATH: \"vendor/bundle\"\n")
        .write(path, model);
    let mut dirs = vec![gem.join("lib")];
    while let Some(dir) = dirs.pop() {
        for path in std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()) {
            if path.is_dir() {
                dirs.push(path);
            } else {
                let rel = path.strip_prefix(&gem).unwrap().display().to_string();
                overlay = overlay.write(&format!("vendor/bundle/ruby/3.4.0/gems/jwt-{version}/{rel}"), &std::fs::read_to_string(&path).unwrap());
            }
        }
    }
    overlay
}

pub fn app(version: &str) -> emit_and_run::Overlay {
    app_with(version, "app/models/jwt_forms.rb", include_str!("../jwt_forms.rb"))
}

pub fn expected(version: &str) -> &'static str {
    match version {
        V2 => include_str!("../jwt_forms_2.10.3.expected"),
        V3 => include_str!("../jwt_forms_3.3.1.expected"),
        _ => panic!("no answers recorded for jwt {version}"),
    }
}

/// The lines of a run that the forms print.
pub fn answers(stdout: &str) -> String {
    let labels: Vec<&str> = expected(V3).lines().filter_map(|line| line.split_once(": ").map(|(label, _)| label)).collect();
    stdout
        .lines()
        .filter(|line| line.split_once(": ").is_some_and(|(label, _)| labels.contains(&label)))
        .map(|line| format!("{line}\n"))
        .collect()
}
