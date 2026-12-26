# Tests to do by hand

These tests need an account, a device or another program, so they are not automatic. Use the release
build: `target\release\brume.exe`.

## 1. Spotify

1. Open `https://open.spotify.com` and log in.
2. Play a full track, not a preview. **Expected:** the sound plays, and the tab shows a speaker.
3. Skip to the middle of the track, then to the next one. **Expected:** the sound follows within a
   few seconds.
4. Open another tab and wait one minute. **Expected:** the music does not stop.
5. If playback fails, click the shield in the address bar, turn the blocker off for this site, and
   try again. Write down whether it changes something.

## 2. Apple Music

1. Open `https://music.apple.com` and log in. The login opens a second tab, or a frame in the page.
   **Expected:** you come back to the player logged in.
2. Play a full track, longer than 30 seconds. **Expected:** the sound does not stop at 30 seconds,
   which would mean that the DRM is refused.
3. Do steps 3 to 5 of the Spotify test.

## 3. Staying logged in

1. On Spotify, click the icon on the left of the address and choose to keep the data of this site.
2. Close Brume, wait five seconds, start it again and open Spotify. **Expected:** you are still
   logged in.
3. Do the same with Apple Music without keeping its data. **Expected:** you are logged out.

## 4. Mullvad mode with the real VPN

1. Connect the Mullvad application.
2. Turn on the Mullvad mode in the settings. **Expected:** the tunnel of the toolbar says that the
   proxy answers.
3. Open `https://mullvad.net/check`. **Expected:** you are connected through Mullvad, and there is no
   DNS or WebRTC leak.
4. Disconnect the Mullvad application, then reload the page. **Expected:** the page does not load,
   and Brume says that the proxy does not answer.
5. Connect again and reload. **Expected:** the page loads.

## 5. Camera and microphone

1. Open `https://webrtc.github.io/samples/src/content/devices/input-output/`.
2. **Expected:** Brume asks for the camera, then for the microphone. After "Allow", the image
   appears.
3. Click the icon on the left of the address. **Expected:** both permissions are listed and can be
   removed.

## 6. Dialogs of Windows

The window that asks for the file belongs to Windows, or to the program that replaces it: the automatic
tests cannot use it.

1. Add two bookmarks, then open Settings, Bookmarks, "Export" and save the file.
2. Delete a bookmark, then choose "Import bookmarks" and open the same file. **Expected:** Brume says how many
   bookmarks it added, and the one you deleted is back.
3. In the settings, "Downloads", choose another folder, then download a file. **Expected:** the settings show
   this folder, and the file is there.
4. Turn on "Ask where to save" and download a file again. **Expected:** Windows asks for the place, with the
   name of the file already written. Cancel: nothing is saved. Again, and save: the file is there.

## 7. Installer

The automatic tests use other folders and a private registry file, on a screen at 100 %. These steps
install Brume for real: use a Windows account without a Brume that matters, or a virtual machine. One
without Visual Studio also shows that no library is missing.

1. Download `brume-<version>-setup.exe` with a browser and open it. **Expected:** Windows warns that it
   does not know the publisher. After "More info" and "Run anyway", the dialog of the installer opens. No
   administrator password is asked.
2. Do it again with the scale of the screen at 150 %. **Expected:** the texts are sharp and none is cut.
3. Choose "Install", then "Open Brume". **Expected:** each dialog comes in front of the other windows.
   Brume opens, and is found by typing its name in the Start menu. The shortcut on the desktop has its
   icon.
4. Close Brume and open the settings of Windows, Apps, Installed apps. **Expected:** Brume is there with
   its icon, its version and its size.
5. Uninstall it from there and keep the data. **Expected:** Brume leaves the list. Nothing named
   `brume-uninstall` is left in `%TEMP%`, and `%LOCALAPPDATA%\Programs\Brume` is gone.
6. Install it again. **Expected:** the bookmarks are back. Uninstall it and delete the data.
   **Expected:** `%LOCALAPPDATA%\Brume` is gone too.

## 8. Sandbox

Windows Sandbox is not turned on by Brume, and the computer used for the tests does not have it. Turn it
on in "Turn Windows features on or off", then start Windows again. It needs an edition Pro, Enterprise or
Education.

1. Run `cargo build --release --example sandbox_probe`. The probe is harmless: it tries to reach two
   addresses, to read folders of the user and to write in the shared folder, then says what worked.
2. Put `target\release\examples\sandbox_probe.exe` on a local web server, for example with
   `python -m http.server`, and download it with Brume. **Expected:** the toolbar asks for an answer, and
   nothing is in the downloads folder.
3. In the panel, open the details. **Expected:** the size, the address of the server, no signature, and
   the same SHA-256 as `Get-FileHash`.
4. Choose "Open in the sandbox", keep the network off, and open. **Expected:** the sandbox shows a folder
   with this file only. Nothing has started by itself.
5. Open the probe inside of the sandbox. **Expected:** every line says that the attempt was blocked.
6. Copy a text in Windows and try to paste it in the sandbox. **Expected:** nothing is pasted.
7. In PowerShell, outside, run `Get-Process *sandbox*`. **Expected:** at least one of
   `WindowsSandbox`, `WindowsSandboxClient` and `WindowsSandboxRemoteSession`. If the names are others,
   tell us: Brume uses them to know when the sandbox is closed.
8. Close the sandbox. **Expected:** `%LOCALAPPDATA%\Brume\sandbox` is gone a few seconds later, and Brume
   offers the sandbox again.
9. Do it again with the network on. **Expected:** a warning first, then only the network lines of the
   probe say that it got through.

## 9. Import and passwords

The automatic tests use made-up profiles and never open the dialogs of Windows.

1. In the settings, "Import", choose "Start". **Expected:** your browsers and the names of their profiles.
2. Choose one, select a few sites and import. **Expected:** the summary has the numbers that you expect, and
   the bookmarks are on the new tab page. Nothing changed in the other browser.
3. With Firefox, import a site where you are signed in, then open it. **Expected:** you still are. Some
   sites notice the change of browser and ask again.
4. In another browser, export the passwords in a CSV file. Choose it in Brume. **Expected:** the number of
   passwords, then an offer to erase the file. Accept. **Expected:** the file is gone, and it is not in the
   recycle bin.
5. Open the sign-in page of one of these sites. **Expected:** a key in the address bar. Click it, then the
   name. **Expected:** the form is filled, not sent.
6. In the settings, "Passwords", choose the eye of a line. **Expected:** Windows Hello asks for your face,
   your finger or your PIN, above Brume. Cancel: nothing is shown. Again, and accept: the password is
   shown, then hidden after 30 seconds.
7. On a computer where Windows Hello is not set up, choose the eye. **Expected:** Brume says that Windows
   Hello is not set up, and shows nothing. The forms can still be filled.
8. In "Import", undo this import. **Expected:** the bookmarks, the passwords and the cookies that it added
   are gone.

## 10. VirusTotal

The automatic tests use a false VirusTotal. The real one was only asked with a wrong key, which it refused.
You need a free account and its key.

1. In the settings, "VirusTotal", paste the key and save. **Expected:** the switch appears, turned on.
2. Download the installer of a well known program. In the panel, choose "Analyze". **Expected:** the number
   of antiviruses, a date, and a link to the report.
3. Write a small `.bat` file of your own, put it on a site or in a cloud folder, and download it. Choose
   "Analyze". **Expected:** VirusTotal does not know it.
4. Choose "Send the file…", then cancel. **Expected:** nothing leaves. Choose it again and accept.
   **Expected:** the file is sent. A few minutes later, "Analyze" shows a report.
5. Choose "Analyze" five times in a minute. **Expected:** the fifth one is refused by Brume.
6. Turn the network off and choose "Analyze". **Expected:** VirusTotal is not responding.
7. Erase the key in the settings. **Expected:** "Analyze" leads to the settings again.

## 11. A file written by a page

A page can ask Windows where to write a file, without any download. The automatic tests cannot answer the
dialog of Windows.

1. Save these lines as `write.html` in an empty folder, run `python -m http.server` there, and open
   `http://localhost:8000/write.html`:

   ```html
   <button onclick="save('test.exe')">exe</button> <button onclick="save('test.iso')">iso</button>
   <script>
     async function save(suggestedName) {
       const file = await showSaveFilePicker({ suggestedName });
       const writer = await file.createWritable();
       await writer.write("text");
       await writer.close();
     }
   </script>
   ```

2. Choose "exe", then a folder. **Expected:** no file with a content is in the folder.
3. Choose "iso", then a folder. **Expected:** the file is there, as you chose it. In PowerShell,
   `Get-Content test.iso -Stream Zone.Identifier` shows `ZoneId=3`. If it also shows an address, tell us.
