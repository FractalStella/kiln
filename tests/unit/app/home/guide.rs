use super::*;
#[test]
fn every_step_leads_to_a_module_that_exists() {
    for path in &PATHS {
        assert!(path.steps.len() >= 3, "{}", path.title);
        for s in path.steps {
            assert!(suite::module(s.module).is_some(), "{}: {}", path.title, s.module);
        }
    }
}
