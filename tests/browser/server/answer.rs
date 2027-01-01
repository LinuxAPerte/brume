//! What a local site can answer.

/// What the site answers at one address.
#[derive(Clone, Copy)]
pub enum Answer {
    Page(&'static str),
    /// What comes before the answer, whole lines of the answer, then the page.
    Headed(&'static str, &'static str, &'static str),
    /// A status and what goes with it.
    Reply(&'static str, &'static str),
    /// The page for a visitor with the password, then the one of the refusal.
    Locked(&'static str, &'static str),
    Script(&'static str),
    /// A text that the engine may keep in its cache.
    Cached(&'static str),
    Image,
    /// A picture of 32 pixels that is all of the color `ICON`.
    #[cfg_attr(
        windows,
        expect(dead_code, reason = "only a test of Linux looks at it")
    )]
    Icon,
    /// A film of three seconds with a sound, in H.264: a green rectangle and a note, drawn, played and
    /// recorded by a page made for this project.
    Clip,
    Redirect(&'static str),
    /// The engine sends there again what it has just sent here.
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "only a test of Windows sends a form there")
    )]
    PassOn(&'static str),
    /// The bytes given by [`file`](super::file), to be saved.
    File,
    /// These bytes, to be saved.
    Program(&'static str),
    /// The same for bytes that are not a text.
    #[cfg_attr(
        target_os = "linux",
        expect(dead_code, reason = "only Windows replaces its own program")
    )]
    Bytes(&'static [u8]),
    /// The next one for each request, then the last one again.
    #[cfg_attr(
        not(feature = "update-tests"),
        expect(dead_code, reason = "only a store of the tests gives it")
    )]
    Successive(&'static [&'static [u8]]),
    /// The size of these bytes and the first half of them. Then the connection is lost, or stays open.
    #[cfg_attr(
        not(feature = "update-tests"),
        expect(dead_code, reason = "only a program of the tests downloads it")
    )]
    Half {
        content: &'static [u8],
        stays_open: bool,
    },
    /// One content for each request, to be saved. The last one is given again.
    Programs(&'static [&'static str]),
    /// The bytes of `File`, sent in a few seconds.
    PacedFile,
    /// The same bytes. The connection is lost these milliseconds after the first half, and no other
    /// works before `mend`.
    CutFile(u64),
    /// Ends properly, long before the announced size, every time.
    ShortFile,
    /// The page, once `mend` was called.
    HeldPage(&'static str),
    /// The size of the file, and its bytes once `mend` was called. Only for the first request: the
    /// others lose the connection.
    HeldFile,
    /// A file that takes minutes to arrive.
    SlowFile,
    /// The connection stays open without any answer.
    Silence,
    /// The site can send news to the page at any time, but has none.
    News,
    /// The connection is closed without any answer.
    HangUp,
}
