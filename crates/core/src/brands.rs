// Read-only identities shared by the service, peer checks and synchronous hook.
pub struct Brand {
    pub id: &'static str,
    pub label: &'static str,
    pub processes: &'static [&'static str],
    pub controls: bool,
}
pub static ALL: &[Brand] = include!(concat!(env!("OUT_DIR"), "/brands.rs"));
pub fn by_id(id: &str) -> Option<&'static Brand> {
    ALL.iter().find(|entry| entry.id == id)
}
pub fn by_process(name: &str) -> Option<&'static Brand> {
    ALL.iter().find(|entry| entry.processes.contains(&name))
}
