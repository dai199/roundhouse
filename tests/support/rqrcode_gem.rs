//! An app with rqrcode in its bundle, and what the gem itself answers to the same forms (`tests/rqrcode_forms.rb`).

#[path = "prerequisite.rs"]
mod prerequisite;
use super::emit_and_run;

const GEMS: [(&str, &str); 3] = [("rqrcode", "3.2.0"), ("rqrcode_core", "2.1.0"), ("chunky_png", "1.4.0")];
pub const ASSERTIONS: &str = "QrForms.new.run\n";

pub fn app() -> Option<emit_and_run::Overlay> {
    let fixture = roundhouse::fixtures::real_blog();
    let gemfile = std::fs::read_to_string(fixture.join("Gemfile")).unwrap() + "gem \"rqrcode\"\n";
    let specs = "\n    chunky_png (1.4.0)\n    rqrcode (3.2.0)\n      chunky_png (~> 1.0)\n      rqrcode_core (~> 2.0)\n    rqrcode_core (2.1.0)\n\nPLATFORMS";
    let mut overlay = emit_and_run::real_blog()
        .write("Gemfile", &gemfile)
        .edit("Gemfile.lock", "\n\nPLATFORMS", specs)
        .edit("Gemfile.lock", "DEPENDENCIES\n", "DEPENDENCIES\n  rqrcode\n")
        .write(".bundle/config", "---\nBUNDLE_PATH: \"vendor/bundle\"\n")
        .write("app/models/qr_forms.rb", include_str!("../rqrcode_forms.rb"));
    for (name, version) in GEMS {
        let out = std::process::Command::new("ruby")
            .args(["-e", &format!("print Gem::Specification.find_by_name('{name}', '{version}').gem_dir")])
            .output()
            .expect("spawn ruby");
        if !out.status.success() {
            prerequisite::missing(&format!("{name} {version} installed"));
            return None;
        }
        let gem = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).into_owned());
        let mut dirs = vec![gem.join("lib")];
        while let Some(dir) = dirs.pop() {
            for path in std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()) {
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "rb") {
                    let rel = path.strip_prefix(&gem).unwrap().display().to_string();
                    overlay = overlay.write(&format!("vendor/bundle/ruby/3.4.0/gems/{name}-{version}/{rel}"), &std::fs::read_to_string(&path).unwrap());
                }
            }
        }
    }
    Some(overlay)
}

pub fn expected() -> &'static str {
    include_str!("../rqrcode_forms.expected")
}

/// The lines of a run that the forms print.
pub fn answers(stdout: &str) -> String {
    let labels: Vec<&str> = expected().lines().filter_map(|line| line.split_once(": ").map(|(label, _)| label)).collect();
    stdout
        .lines()
        .filter(|line| line.split_once(": ").is_some_and(|(label, _)| labels.contains(&label)))
        .map(|line| format!("{line}\n"))
        .collect()
}
