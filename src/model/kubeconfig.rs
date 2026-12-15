use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Teleport {
    pub kube_cluster: String,
    pub tsh: String,
    pub proxy: Option<String>,
    pub cluster: Option<String>,
    pub env: Vec<(String, String)>,
    pub insecure: bool,
}

pub fn teleport_clusters(json: &str) -> HashMap<String, Teleport> {
    let Ok(config) = serde_json::from_str::<Value>(json) else {
        return HashMap::new();
    };
    let clusters: HashMap<&str, Teleport> = named(&config, "users", "user")
        .filter_map(|(name, user)| Some((name, tsh_cluster(user.get("exec")?)?)))
        .collect();
    let mut contexts: HashMap<String, Teleport> = named(&config, "contexts", "context")
        .filter_map(|(name, context)| {
            let user = context.get("user")?.as_str()?;
            Some((name.to_string(), clusters.get(user)?.clone()))
        })
        .collect();
    if let Some(current) = config
        .get("current-context")
        .and_then(Value::as_str)
        .and_then(|name| contexts.get(name))
    {
        contexts.insert(String::new(), current.clone());
    }
    contexts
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

fn tsh_cluster(exec: &Value) -> Option<Teleport> {
    let tsh = exec.get("command")?.as_str()?;
    if Path::new(tsh).file_name()? != "tsh" {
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
    Some(Teleport {
        kube_cluster: flag(&args, "--kube-cluster")?,
        tsh: tsh.to_string(),
        proxy: flag(&args, "--proxy"),
        cluster: flag(&args, "--teleport-cluster"),
        env: exec
            .get("env")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|pair| {
                Some((
                    pair.get("name")?.as_str()?.to_string(),
                    pair.get("value")?.as_str()?.to_string(),
                ))
            })
            .collect(),
        insecure: args.contains(&"--insecure"),
    })
}

fn flag(args: &[&str], name: &str) -> Option<String> {
    let joined = format!("{name}=");
    args.iter()
        .zip(args.iter().skip(1).map(Some).chain([None]))
        .find_map(|(arg, next)| match *arg {
            arg if arg == name => next.copied(),
            _ => arg.strip_prefix(joined.as_str()),
        })
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}
