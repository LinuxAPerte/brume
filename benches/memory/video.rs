//! Waits until a video plays, after having refused the cookies.

use std::{
    thread,
    time::{Duration, Instant},
};

use super::browsers::{Session, cookies::button};

/// Big Buck Bunny, a free film that lasts ten minutes.
pub const YOUTUBE: &str = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";
const PATIENCE: Duration = Duration::from_secs(150);

/// `REFUSE` is the button that refuses the cookies. Gives `playing` once the film itself is on screen, without the messages and the advertisements.
const PLAY: &str = r#"(() => {
  const refuse = REFUSE;
  if (refuse) { refuse.click(); return 'cookies'; }
  const video = document.querySelector('video');
  if (!video) return 'no video';
  if (document.querySelector('.ad-showing')) {
    document.querySelector('[class*="ytp-skip-ad"], [class*="ytp-ad-skip"]')?.click();
    return 'advertisement';
  }
  if (video.paused) { video.play(); return 'paused'; }
  // YouTube wants an account: nothing is done to get around it, and the figure is not counted.
  if (!video.readyState && document.querySelector('.ytp-error, yt-playability-error-supported-renderers'))
    return 'refused';
  return video.currentTime > 5 ? 'playing' : 'starting';
})()"#;

const STATE: &str = r#"(() => {
  const video = document.querySelector('video');
  if (!video) return 'no video';
  return `${video.videoWidth}x${video.videoHeight}, ${Math.round(video.currentTime)} s, `
    + `paused: ${video.paused}, muted: ${video.muted}, page ${document.visibilityState}`;
})()"#;

/// Returns false if the site refuses. Otherwise, gives up after a while: the state of the video is read
/// again with each figure.
pub fn play(session: &Session, address: &str) -> bool {
    let deadline = Instant::now() + PATIENCE;
    let play = PLAY.replace("REFUSE", &button("refuser|reject"));
    while Instant::now() < deadline {
        match session.run_in(address, &play).as_deref() {
            Some("playing") => return true,
            Some("refused") => return false,
            _ => thread::sleep(Duration::from_secs(1)),
        }
    }
    true
}

/// The error is the state of a video that does not play, or not in a page as visible as it must be.
pub fn state(session: &Session, address: &str, visibility: &str) -> Result<String, String> {
    let state = session.run_in(address, STATE).unwrap_or_default();
    if state.contains("paused: false") && state.ends_with(visibility) {
        Ok(state)
    } else {
        Err(state)
    }
}
