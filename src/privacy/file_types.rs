//! Types of files that can harm the computer when they are opened.

use std::path::Path;

/// What the engine holds back until the user accepts it. It does not say which file it holds, so
/// this list was made by downloading every known type. The engine renames `lnk`, `local`, `scf` and
/// `url`, but the user can type them back.
const HARMFUL: &str = "\
    accda accdb accde accdr ad ade adp app application appref-ms appx appxbundle asp asx bas \
    bat bgi cer cfg chi chm class cmd com cpi cpl crt crx der diagcab diagcfg diagpkg dll drv \
    efi eml exe fon fxp gadget grp hlp hta htt img inf ini ins inx iqy isp isu jar jnlp job js \
    jse library-ms lnk local mad maf mag mam manifest maq mar mas mat mau mav maw mda mdb mde \
    mdt mdw mdz mht mhtml mmc mof msc msg msh msh1 msh1xml msh2 msh2xml mshxml msi msix \
    msixbundle msp mst ocx ops oxt paf partial pcd pif pl plg prf prg ps1 ps1xml ps2 ps2xml \
    psc1 psc2 psm1 pst py pyc pyd pyo pyw pyz pyzw rb reg rels rgs scf scr sct search-ms \
    settingcontent-ms shb shs slk spl swf sys u3p url vb vbe vbs vbscript vdx vsd vsdm vsdx \
    vsmacros vss vssm vssx vst vstm vstx vsw vsx vtx website ws wsc wsf wsh xbap xll xml xnk \
    xrm-ms xsd xsl";

/// What the engine lets through, although Windows mounts it, installs it, connects to it or runs what
/// it holds: disk images, packages, certificates, remote desktops, themes, documents with macros.
const HARMFUL_TOO: &str = "\
    a3x ahk air appcontent-ms appinstaller asa au3 bash cat cdx cdxml cnt contact csh deskthemepack doc docm dot dotm dqy \
    group hpj iso its ksh mlc msrcincident msstyles msu odc one onepkg oqy osdx p12 p7b p7c perfmoncfg \
    pfx pot potm ppam ppkg pps ppsm ppt pptm printerexport psd1 pssc rbw rdp rqy searchconnector-ms sh \
    sldm spc sst stl theme themepack udl vbp vhd vhdx vsix vsto wbk wcx webpnp whl winget wiz wll wsb wsl xla \
    xlam xlk xls xlsb xlsm xlt xltm xlw xpi";

/// Programs, packages and launchers of Linux.
#[cfg(target_os = "linux")]
const HARMFUL_HERE: &str = "\
    appimage bin bundle deb desktop elf fish flatpak flatpakref flatpakrepo ko out repo rpm run \
    service snap so zsh";
#[cfg(windows)]
const HARMFUL_HERE: &str = "";

/// Extension in lower case, as Windows ignores the case.
pub fn extension(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Windows drops the points and the spaces at the end.
    let name = name.trim_end_matches(['.', ' ']);
    // Not `Path::extension`: Windows sees a disk image in a file that is only named `.iso`.
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    extension.to_lowercase()
}

pub fn can_harm(extension: &str) -> bool {
    [HARMFUL, HARMFUL_TOO, HARMFUL_HERE]
        .into_iter()
        .flat_map(str::split_ascii_whitespace)
        .any(|harmful| harmful == extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_programs_and_the_like_can_harm() {
        let can_harm = |name: &str| can_harm(&extension(Path::new(name)));
        for name in [
            "a.exe",
            "B.DLL",
            "photo.jpg.Msi",
            "a b.settingcontent-ms",
            "lien.url",
            "a.exe. .",
            "Windows.ISO",
            "budget.xlsm",
            "Lettre.DOC",
            "a.wsb",
            ".iso",
            "setup.winget",
            "distribution.wsl",
        ] {
            assert!(can_harm(name), "{name}");
        }
        #[cfg(target_os = "linux")]
        for name in [
            "Jeu.AppImage",
            "jeu.desktop",
            "a.deb",
            "install.sh",
            "a.run",
        ] {
            assert!(can_harm(name), "{name}");
        }
        for name in [
            "a.txt",
            "a.pdf",
            "exe",
            "a.exe.zip",
            "a.docx",
            "a.",
            ".gitignore",
            "",
        ] {
            assert!(!can_harm(name), "{name}");
        }
    }
}
