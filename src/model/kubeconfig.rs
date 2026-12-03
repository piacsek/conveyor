use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

pub fn teleport_clusters(json: &str) -> HashMap<String, String> {
    let Ok(config) = serde_json::from_str::<Value>(json) else {
        return HashMap::new();
    };
    let clusters: HashMap<&str, String> = named(&config, "users", "user")
        .filter_map(|(name, user)| Some((name, tsh_cluster(user.get("exec")?)?)))
        .collect();
    named(&config, "contexts", "context")
        .filter_map(|(name, context)| {
            let user = context.get("user")?.as_str()?;
            Some((name.to_string(), clusters.get(user)?.clone()))
        })
        .collect()
}

fn named<'a>(
    config: &'a Value,
    list: &str,
    field: &'a str,
) -> impl Iterator<Item = (&'a str, &'a Value)> {
    config
        .get(list)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(move |entry| Some((entry.get("name")?.as_str()?, entry.get(field)?)))
}

fn tsh_cluster(exec: &Value) -> Option<String> {
    let command = Path::new(exec.get("command")?.as_str()?);
    if command.file_name()? != "tsh" {
        return None;
    }
    let args: Vec<&str> = exec
        .get("args")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if args.get(..2)? != ["kube", "credentials"] {
        return None;
    }
    args.iter()
        .find_map(|arg| arg.strip_prefix("--kube-cluster="))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}
