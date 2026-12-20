use crate::{
    Result, Target, check,
    component::{Component, Role},
    release::HostResult,
};
pub fn validate(components: &[Component], h: &HostResult) -> Result<()> {
    check(
        matches!(h.scope.as_str(), "smoke" | "full")
            && matches!(h.outcome.as_str(), "pass" | "fail"),
    )?;
    check(
        [&h.os_version, &h.host_name, &h.host_version, &h.evidence]
            .iter()
            .all(|s| !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)),
    )?;
    let mut matches = components
        .iter()
        .filter(|c| c.id == h.component_id && c.role == Role::Vst3)
        .flat_map(|c| &c.builds)
        .filter(|b| b.target == h.target);
    check(
        matches
            .next()
            .is_some_and(|b| b.archive_sha256 == h.archive_sha256)
            && matches.next().is_none(),
    )
}
pub fn qualified(
    components: &[Component],
    h: &HostResult,
    component: &str,
    target: Target,
    scope: &str,
) -> bool {
    h.component_id == component
        && h.target == target
        && h.outcome == "pass"
        && h.scope == scope
        && validate(components, h).is_ok()
}
