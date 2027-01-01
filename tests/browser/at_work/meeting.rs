//! A meeting: the camera, the microphone, the sound, and a window that is shared.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    server::{Answer::*, Site},
};

/// The engine imitates a camera and a microphone. The questions stay.
const DEVICES: &str = "--use-fake-device-for-media-stream";

const MEETING: &str = "<title>Meeting</title><button id=join onclick='join()'>Join</button>
    <button id=share onclick='share()'>Share</button><video id=other autoplay muted></video><script>
    let state = 'out', local, screen, one, two;
    async function join() {
      try {
        local = await navigator.mediaDevices.getUserMedia({ video: true, audio: true });
        [one, two] = [new RTCPeerConnection(), new RTCPeerConnection()];
        one.onicecandidate = ({ candidate }) => two.addIceCandidate(candidate);
        two.onicecandidate = ({ candidate }) => one.addIceCandidate(candidate);
        two.ontrack = ({ streams }) => { other.srcObject = streams[0] };
        for (const track of local.getTracks()) one.addTrack(track, local);
        await one.setLocalDescription(await one.createOffer());
        await two.setRemoteDescription(one.localDescription);
        await two.setLocalDescription(await two.createAnswer());
        await one.setRemoteDescription(two.localDescription);
        state = 'in';
      } catch (error) { state = error.name }
    }
    async function share() {
      try {
        screen = await navigator.mediaDevices.getDisplayMedia({ video: true });
        state = 'sharing';
      } catch (error) { state = error.name }
    }
    const devices = async () => (await navigator.mediaDevices.enumerateDevices())
      .filter(({ label }) => label).map(({ kind }) => kind);
    </script>";

fn answer(browser: &Browser, permission: &str, allow: bool) {
    browser.until(&format!("S.question?.permission === '{permission}'"));
    let id = browser.get("S.question.id");
    browser.send(
        "answer-permission",
        json!({ "id": id, "allow": allow, "remember": false }),
    );
}

#[test]
fn a_meeting_has_the_camera_the_microphone_and_a_shared_window() {
    let site = Site::start(&[("/", Page(MEETING))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--engine-options", DEVICES, &site.url("/")]);
    let view = browser.loaded(&site.url("/"));

    view.click("#join");
    answer(&browser, "microphone", true);
    answer(&browser, "camera", true);
    view.until("state !== 'out'");
    assert_eq!(view.eval("state"), "in");
    // The image went through a call, and moves.
    view.until("other.videoWidth > 0 && other.currentTime > 0.5");
    assert_eq!(
        view.eval(
            "local.getTracks().map(({ kind, readyState }) => kind + ' ' + readyState).sort()"
        ),
        json!(["audio live", "video live"])
    );
    // The tool can offer the choice of the devices, with their names.
    let kinds = view.eval("devices().then((kinds) => [...new Set(kinds)].sort())");
    assert_eq!(kinds, json!(["audioinput", "audiooutput", "videoinput"]));

    view.click("#share");
    // The engine shows a list inside the page. This desktop has one window, the one of the test: it is the first choice.
    wait_until("the window is shared", || {
        thread::sleep(Duration::from_millis(700));
        browser.click_window(0.47, 0.3);
        thread::sleep(Duration::from_millis(300));
        browser.click_window(0.766, 0.578);
        view.eval("state") != "in"
    });
    assert_eq!(view.eval("state"), "sharing");
    assert_eq!(
        view.eval("screen.getVideoTracks()[0].getSettings().displaySurface"),
        "window"
    );
    // Its image does not come here: Windows draws nothing for a desktop that nobody sees.
    // The meeting goes on in its tab while the user looks at another one.
    browser.run("new-tab");
    let before = view.eval("other.currentTime").as_f64().unwrap();
    view.until(&format!("other.currentTime > {before} + 1"));
    browser.close();
}

#[test]
fn a_refused_meeting_is_mended_from_this_page() {
    let site = Site::start(&[("/", Page(MEETING))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_with(&["--engine-options", DEVICES, &site.url("/")]);
    let view = browser.loaded(&site.url("/"));
    view.click("#join");
    answer(&browser, "microphone", true);
    answer(&browser, "camera", false);
    view.until("state === 'NotAllowedError'");
    // The switch of the panel "This page". The other answer still counts.
    let origin = site.url("");
    browser.send(
        "set-permission",
        json!({ "origin": origin, "permission": "camera", "allow": true }),
    );
    view.click("#join");
    view.until("state === 'in'");
    assert_eq!(browser.get("S.question"), json!(null));
    browser.close();
}
