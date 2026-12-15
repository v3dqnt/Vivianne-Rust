//! Tests for `media.rs`.

use super::*;
use serde_json::json;

#[test]
fn a_submit_says_where_to_ask() {
    let fal = json!({"request_id": "1", "status_url": "https://queue.fal.run/fal-ai/flux/requests/1/status", "response_url": "https://queue.fal.run/fal-ai/flux/requests/1"});
    let q = parse_submit(&fal).unwrap();
    assert!(on_host(Service::Fal, &q.status_url) && q.response_url.is_some());
    let hf = json!({"status": "queued", "request_id": "2", "status_url": "https://api.higgsfield.ai/requests/2/status"});
    assert_eq!(parse_submit(&hf).unwrap().response_url, None);
    assert!(parse_submit(&json!({"detail": "bad"})).unwrap_err().contains("bad"));
    assert!(!on_host(Service::Fal, "https://evil.example/queue.fal.run/x"));
    assert!(!on_host(Service::Higgsfield, "http://api.higgsfield.ai/x"));
}

#[test]
fn statuses_are_read_per_service() {
    assert_eq!(parse_status(Service::Fal, &json!({"status": "IN_QUEUE"})), Status::Waiting);
    assert_eq!(parse_status(Service::Fal, &json!({"status": "COMPLETED"})), Status::Done);
    assert!(matches!(parse_status(Service::Fal, &json!({"status": "COMPLETED", "error": "oom"})), Status::Failed(w) if w.contains("oom")));
    assert_eq!(parse_status(Service::Higgsfield, &json!({"status": "in_progress"})), Status::Waiting);
    assert!(matches!(parse_status(Service::Higgsfield, &json!({"status": "nsfw"})), Status::Failed(_)));
}

#[test]
fn outputs_are_found_in_every_shape() {
    let image = json!({"images": [{"url": "https://v3.fal.media/a.jpeg", "content_type": "image/jpeg"}], "seed": 1});
    assert_eq!(parse_outputs(&image), [Output { url: "https://v3.fal.media/a.jpeg".into(), kind: Kind::Image, media_type: Some("image/jpeg".into()) }]);
    assert_eq!(parse_outputs(&json!({"video": {"url": "https://x/v.mp4"}}))[0].kind, Kind::Video);
    assert_eq!(parse_outputs(&json!({"audio_url": "https://x/s.mp3"}))[0].kind, Kind::Audio);
    assert_eq!(parse_outputs(&json!({"status": "completed", "audios": [{"url": "https://x/1.wav"}, {"url": "https://x/2.wav"}]})).len(), 2);
    assert!(parse_outputs(&json!({"image": {"url": "http://x/plain.png"}})).is_empty());
    assert!(parse_outputs(&json!({"image": {"url": "file:///etc/passwd"}})).is_empty());
}

#[test]
fn endings_come_from_the_type_then_the_url() {
    assert_eq!(ending(Kind::Image, Some("image/jpeg"), "https://x/a"), "jpg");
    assert_eq!(ending(Kind::Video, None, "https://x/clip.webm?sig=1"), "webm");
    assert_eq!(ending(Kind::Audio, None, "https://x/noext"), "mp3");
}

#[test]
fn a_kind_is_off_until_a_model_is_picked() {
    let settings = json!({"media": {"image": {"service": "fal", "model": "fal-ai/flux/schnell"}, "video": {"service": "nope", "model": "x"}, "audio": {"service": "fal", "model": "../x"}}});
    assert_eq!(pick_in(&settings, Kind::Image).unwrap().model, "fal-ai/flux/schnell");
    assert!(pick_in(&settings, Kind::Video).is_none() && pick_in(&settings, Kind::Audio).is_none());
    assert!(pick_in(&json!({}), Kind::Image).is_none());
    assert!(Kind::Video.deadline() > Kind::Image.deadline());
    assert_eq!((backoff(1), backoff(3), backoff(9)), (Duration::from_secs(1), Duration::from_secs(4), Duration::from_secs(8)));
}

#[test]
fn model_ids_are_checked_and_prompts_land_in_the_right_field() {
    assert!(valid_model("fal-ai/flux/schnell") && valid_model("higgsfield-ai/soul/v2/standard"));
    assert!(!valid_model("../secrets") && !valid_model("a b") && !valid_model("/root") && !valid_model("x?y=1"));
    assert_eq!(input_for(Kind::Audio, "xai/tts/v1", "hi", None), json!({"text": "hi"}));
    assert_eq!(input_for(Kind::Video, "fal-ai/veo3.1/fast", "a cat", Some(&json!({"duration": "4s"}))), json!({"prompt": "a cat", "duration": "4s"}));
}
