use crate::utils::{self, PwNode};
use anyhow::Context;
use std::collections::HashSet;
use std::process::{Command, Stdio};
fn get_physical_sink_names(nodes: &[PwNode]) -> Vec<String> {
    let mut sinks = Vec::new();
    for node in nodes {
        if let Some(info) = &node.info
            && let Some(props) = &info.props
        {
            if props.media_class.as_deref() != Some("Audio/Sink") {
                continue;
            }
            if props.factory_name.as_deref() == Some("support.null-audio-sink") {
                continue;
            }
            if let Some(name) = &props.node_name
                && !utils::IGNORED_SINKS.contains(&name.as_str())
            {
                sinks.push(name.clone());
            }
        }
    }
    sinks.sort();
    sinks
}
fn parse_active_links(output: &str, source: &str, valid_targets: &[String]) -> HashSet<String> {
    let mut active = HashSet::new();
    let mut current_section = String::new();
    let prefix = format!("{}:", source);
    for line in output.lines() {
        let trimmed = line.trim();
        if !line.starts_with(|c: char| c.is_whitespace()) {
            current_section = trimmed.to_string();
            continue;
        }
        if current_section.starts_with(&prefix)
            && line.contains("->")
            && let Some(part) = line.split("->").nth(1)
        {
            let target_port = part.trim();
            let target_node = target_port.split(':').next().unwrap_or("");
            if valid_targets.contains(&target_node.to_string()) {
                active.insert(target_node.to_string());
            }
        }
    }
    active
}
fn get_active_links(source: &str, valid_targets: &[String]) -> HashSet<String> {
    let output = utils::exec_output("pw-link", &["-l"]).unwrap_or_default();
    parse_active_links(&output, source, valid_targets)
}
fn next_sink<'a>(physical: &'a [String], active: &HashSet<String>) -> &'a str {
    let mut next_index = 0;
    if !active.is_empty() {
        let last_active = active
            .iter()
            .max_by_key(|name| physical.iter().position(|r| r == *name))
            .unwrap();
        if let Some(idx) = physical.iter().position(|r| r == last_active) {
            next_index = (idx + 1) % physical.len();
        }
    }
    &physical[next_index]
}
fn set_link(source: &str, sink: &str, unlink: bool) {
    let mut args_fl = Vec::new();
    if unlink {
        args_fl.push("-d".to_string());
    }
    args_fl.push(format!("{}:monitor_FL", source));
    args_fl.push(format!("{}:playback_FL", sink));
    let mut args_fr = Vec::new();
    if unlink {
        args_fr.push("-d".to_string());
    }
    args_fr.push(format!("{}:monitor_FR", source));
    args_fr.push(format!("{}:playback_FR", sink));
    let _ = Command::new("pw-link")
        .args(&args_fl)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let _ = Command::new("pw-link")
        .args(&args_fr)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
pub fn run() -> anyhow::Result<()> {
    let nodes = utils::get_all_sinks().context("Failed to get sinks")?;
    let physical = get_physical_sink_names(&nodes);
    if physical.is_empty() {
        return Ok(());
    }
    let active_links = get_active_links(utils::VIRTUAL_SINK_TO_CYCLE, &physical);
    let next_sink = next_sink(&physical, &active_links);
    for old in active_links {
        if old != next_sink {
            set_link(utils::VIRTUAL_SINK_TO_CYCLE, &old, true);
        }
    }
    set_link(utils::VIRTUAL_SINK_TO_CYCLE, next_sink, false);
    utils::exec_with_stdin("pw-play", &["-"], utils::NOTIFY_WAV);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn node(id: u32, class: &str, factory: &str, name: &str) -> PwNode {
        PwNode {
            id,
            info: Some(utils::PwInfo {
                props: Some(utils::PwProps {
                    media_class: Some(class.to_string()),
                    factory_name: Some(factory.to_string()),
                    node_name: Some(name.to_string()),
                }),
            }),
        }
    }

    #[test]
    fn physical_sinks_filter_and_sort() {
        let nodes = vec![
            node(3, "Audio/Sink", "api.alsa.pcm.sink", "sink_b"),
            node(1, "Audio/Sink", "api.alsa.pcm.sink", "sink_a"),
            node(2, "Audio/Sink", "support.null-audio-sink", "null"),
            node(4, "Audio/Sink", "api.alsa.pcm.sink", "X1"),
            node(5, "Audio/Source", "api.alsa.pcm.source", "mic"),
            node(6, "Audio/Sink", "api.alsa.pcm.sink", "X2"),
            PwNode { id: 7, info: None },
        ];
        assert_eq!(
            get_physical_sink_names(&nodes),
            names(&["sink_a", "sink_b"])
        );
    }

    #[test]
    fn parses_pw_link_sections() {
        let output = "\
X1:monitor_FL
\tX1:monitor_FL -> sink_a:playback_FL
\tX1:monitor_FR -> sink_b:playback_FR
Other:port
\tOther:port -> sink_c:playback_FL
X2:monitor_FL
\tX2:monitor_FL -> sink_a:playback_FL
malformed
\tX1:monitor_FL -> unknown:playback_FL
\tX1:monitor_FL no arrow
";
        let targets = names(&["sink_a", "sink_b", "sink_c"]);
        let active = parse_active_links(output, "X1", &targets);
        assert_eq!(
            active,
            HashSet::from(["sink_a".to_string(), "sink_b".to_string()])
        );
        assert!(parse_active_links("", "X1", &targets).is_empty());
    }

    #[test]
    fn advances_and_wraps_after_last_active_sink() {
        let physical = names(&["a", "b", "c"]);
        let empty = HashSet::new();
        assert_eq!(next_sink(&physical, &empty), "a");
        assert_eq!(next_sink(&physical, &HashSet::from(["a".to_string()])), "b");
        assert_eq!(next_sink(&physical, &HashSet::from(["b".to_string()])), "c");
        assert_eq!(next_sink(&physical, &HashSet::from(["c".to_string()])), "a");
        let both = HashSet::from(["a".to_string(), "b".to_string()]);
        assert_eq!(next_sink(&physical, &both), "c");
    }
}
