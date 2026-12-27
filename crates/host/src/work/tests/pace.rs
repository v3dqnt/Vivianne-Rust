//! A worker keeps its own pace with a service that says it held a call it could not have.

use super::*;

#[test]
fn a_computer_with_no_model_to_offer_does_not_call_over_and_over() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    service.0.lock().unwrap().holds = true;
    let runtime = Arc::new(Runtime::new().unwrap());
    let mut setup = Setup::new(runtime.clone(), false);
    setup.seats = Some(Vec::new());
    let until = std::time::Instant::now() + Duration::from_secs(6);
    setup.go_on = Box::new(move || std::time::Instant::now() < until);
    let client = Client::new(service.clone(), Some("t".to_owned()));
    runtime.block_on(run(client, setup)).unwrap();
    // The first at once, one more after a second, then at its own pace.
    let calls = service.0.lock().unwrap().said.len();
    assert!((2..=4).contains(&calls), "{calls} calls in six seconds");
}
