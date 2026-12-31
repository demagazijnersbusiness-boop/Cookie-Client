//! Version JSON: rules, library names, profile merging and launch arguments.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

/// Mojang's allow/disallow rules. The last matching rule wins.
pub fn allowed(item: &Value, features: &HashSet<&str>) -> bool {
    let Some(rules) = item["rules"].as_array() else {
        return true;
    };
    let mut allow = false;
    for rule in rules {
        let os = &rule["os"];
        let os_matches = os.is_null()
            || (os["name"].as_str().is_none_or(|n| n == os_name())
                && os["arch"]
                    .as_str()
                    .is_none_or(|a| a == std::env::consts::ARCH)
                && os["version"].is_null()
                && os["versionRange"].is_null());
        let features_match = rule["features"].as_object().is_none_or(|wanted| {
            wanted
                .iter()
                .all(|(name, on)| features.contains(name.as_str()) == on.as_bool().unwrap_or(false))
        });
        if os_matches && features_match {
            allow = rule["action"] == "allow";
        }
    }
    allow
}

/// `group:artifact:version[:classifier][@ext]` to a Maven repository path.
pub fn maven_path(name: &str) -> Option<String> {
    let (name, extension) = name.split_once('@').unwrap_or((name, "jar"));
    let mut parts = name.split(':');
    let (group, artifact, version) = (parts.next()?, parts.next()?, parts.next()?);
    let classifier = parts.next().map(|c| format!("-{c}")).unwrap_or_default();
    Some(format!(
        "{}/{artifact}/{version}/{artifact}-{version}{classifier}.{extension}",
        group.replace('.', "/")
    ))
}

/// Same library in two versions must only be on the classpath once.
fn library_key(name: &str) -> String {
    let mut parts: Vec<&str> = name.split(':').collect();
    if parts.len() > 2 {
        parts.remove(2);
    }
    parts.join(":")
}

/// Lays a loader profile (Fabric/Quilt) over its vanilla parent.
pub fn merge(mut parent: Value, child: &Value) -> Value {
    for key in ["id", "mainClass", "type"] {
        if child[key].is_string() {
            parent[key] = child[key].clone();
        }
    }
    let child_libs = child["libraries"].as_array().cloned().unwrap_or_default();
    let replaced: HashSet<String> = child_libs
        .iter()
        .filter_map(|l| l["name"].as_str())
        .map(library_key)
        .collect();
    let mut libraries = child_libs;
    libraries.extend(
        parent["libraries"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|l| {
                l["name"]
                    .as_str()
                    .is_none_or(|n| !replaced.contains(&library_key(n)))
            }),
    );
    parent["libraries"] = Value::Array(libraries);
    for kind in ["game", "jvm"] {
        if let Some(extra) = child["arguments"][kind].as_array() {
            if let Some(list) = parent["arguments"][kind].as_array_mut() {
                list.extend(extra.iter().cloned());
            } else if kind == "game" && parent["arguments"].is_null() {
                // Legacy parent: keep the old argument string, append below.
                let mut text = parent["minecraftArguments"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                for arg in extra.iter().filter_map(Value::as_str) {
                    text = format!("{text} {arg}");
                }
                parent["minecraftArguments"] = Value::String(text);
            }
        }
    }
    parent
}

fn substitute(argument: &str, values: &HashMap<&str, String>) -> String {
    let mut out = argument.to_owned();
    for (key, value) in values {
        if out.contains("${") {
            out = out.replace(&format!("${{{key}}}"), value);
        }
    }
    out
}

fn expand(list: &Value, features: &HashSet<&str>, values: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in list.as_array().into_iter().flatten() {
        if let Some(text) = item.as_str() {
            out.push(substitute(text, values));
        } else if allowed(item, features) {
            match &item["value"] {
                Value::String(text) => out.push(substitute(text, values)),
                Value::Array(many) => out.extend(
                    many.iter()
                        .filter_map(Value::as_str)
                        .map(|t| substitute(t, values)),
                ),
                _ => {}
            }
        }
    }
    out
}

/// Full Java command line (without the Java executable itself).
pub fn command_line(
    version: &Value,
    extra_jvm: &[String],
    features: &HashSet<&str>,
    values: &HashMap<&str, String>,
) -> Result<Vec<String>, String> {
    let main = version["mainClass"]
        .as_str()
        .ok_or("Version has no main class")?;
    let mut args = extra_jvm.to_vec();
    if version["arguments"]["jvm"].is_array() {
        args.extend(expand(&version["arguments"]["jvm"], features, values));
    } else {
        for text in [
            "-Djava.library.path=${natives_directory}",
            "-cp",
            "${classpath}",
        ] {
            args.push(substitute(text, values));
        }
    }
    args.push(main.to_owned());
    if version["arguments"]["game"].is_array() {
        args.extend(expand(&version["arguments"]["game"], features, values));
    } else {
        let legacy = version["minecraftArguments"].as_str().unwrap_or_default();
        args.extend(legacy.split_whitespace().map(|a| substitute(a, values)));
        if features.contains("has_custom_resolution") {
            for text in [
                "--width",
                "${resolution_width}",
                "--height",
                "${resolution_height}",
            ] {
                args.push(substitute(text, values));
            }
        }
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maven_names() {
        assert_eq!(
            maven_path("net.fabricmc:fabric-loader:1.0").unwrap(),
            "net/fabricmc/fabric-loader/1.0/fabric-loader-1.0.jar"
        );
        assert!(
            maven_path("a.b:c:2:natives-windows")
                .unwrap()
                .ends_with("c-2-natives-windows.jar")
        );
    }

    #[test]
    fn rules_and_arguments() {
        let version = json!({"mainClass": "Main", "arguments": {
            "jvm": ["-cp", "${classpath}"],
            "game": ["--username", "${auth_player_name}",
                {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"},
                {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}], "value": ["--width", "${resolution_width}"]}]}});
        let values = HashMap::from([
            ("classpath", "a.jar".to_owned()),
            ("auth_player_name", "Koek".to_owned()),
            ("resolution_width", "800".to_owned()),
        ]);
        let args = command_line(
            &version,
            &["-Xmx4G".into()],
            &HashSet::from(["has_custom_resolution"]),
            &values,
        )
        .unwrap();
        assert_eq!(
            args,
            [
                "-Xmx4G",
                "-cp",
                "a.jar",
                "Main",
                "--username",
                "Koek",
                "--width",
                "800"
            ]
        );
    }

    #[test]
    fn loader_overrides_parent_libraries() {
        let parent = json!({"id": "1", "mainClass": "A", "libraries": [{"name": "g:x:1"}, {"name": "g:y:1"}],
            "minecraftArguments": "--a"});
        let merged = merge(
            parent,
            &json!({"id": "f", "mainClass": "B", "libraries": [{"name": "g:x:2"}]}),
        );
        assert_eq!(merged["mainClass"], "B");
        assert_eq!(
            merged["libraries"],
            json!([{"name": "g:x:2"}, {"name": "g:y:1"}])
        );
    }
}
