//! Why a start took too long: the processes of the browser, those of the whole machine, and what Windows wrote.

use std::{
    collections::BTreeMap,
    process::{Child, Command, Stdio},
    sync::mpsc::{RecvTimeoutError::Timeout, channel},
    thread,
    time::{Duration, Instant},
};

use super::browsers::Session;

/// A start that takes longer must be explained.
const SLOW: Duration = Duration::from_secs(6);
const INTERVAL: Duration = Duration::from_millis(100);

/// Processor used by every process of the machine since it was started, in seconds.
const MACHINE: &str = "'at ' + (Get-Date -Format HH:mm:ss.fff)
Get-CimInstance Win32_Process | ForEach-Object {
    [pscustomobject]@{ Seconds = [math]::Round(($_.KernelModeTime + $_.UserModeTime) / 1e7, 2); Name = $_.Name
        Id = $_.ProcessId; Parent = $_.ParentProcessId }
} | Sort-Object Seconds -Descending | Select-Object -First 14 | Format-Table -AutoSize | Out-String -Width 150";

const ENGINE: &str = "Get-CimInstance Win32_Process -Filter \"Name = 'msedgewebview2.exe'\" | Sort-Object CreationDate |
    ForEach-Object {
        $type = if ($_.CommandLine -match '--type=(\\S+)') { $Matches[1] } else { 'browser' }
        if ($_.CommandLine -match '--utility-sub-type=(\\S+)') { $type += ' ' + $Matches[1] }
        '{0:HH:mm:ss.fff}  {1,6}  {2}' -f $_.CreationDate, $_.ProcessId, $type
    }";

const EVENTS: &str = "Get-WinEvent -FilterHashtable @{ LogName = 'Application', 'System'
    StartTime = (Get-Date).AddSeconds(-60) } -ErrorAction SilentlyContinue | Sort-Object TimeCreated | ForEach-Object {
        $text = ($_.Message -replace '\\s+', ' ')
        '{0:HH:mm:ss.fff}  {1}  {2} {3}  {4}' -f $_.TimeCreated, $_.LogName, $_.ProviderName, $_.Id,
            $text.Substring(0, [math]::Min(400, $text.Length))
    }";

/// First and last time a process was seen, in milliseconds since the start, and its work.
struct Life {
    born: f64,
    seen: f64,
    work: f64,
}

/// Runs `wait`, which returns once the start is over. `since` is when it was asked for, in milliseconds since 1970.
pub fn watch<T>(session: &Session, since: f64, wait: impl FnOnce() -> T) -> T {
    let (end, ended) = channel::<()>();
    thread::scope(|scope| {
        scope.spawn(move || {
            let clock = Instant::now();
            let (mut lives, mut machine) = (BTreeMap::<u32, Life>::new(), None);
            // The other end is dropped once the page is drawn, or if it never is.
            while ended.recv_timeout(INTERVAL) == Err(Timeout) {
                let seen = clock.elapsed().as_secs_f64() * 1000.0;
                for (process, (created, work)) in session.lives() {
                    let born = created - since;
                    lives.insert(process, Life { born, seen, work });
                }
                if clock.elapsed() >= SLOW && machine.is_none() {
                    machine = Some(run(MACHINE));
                }
            }
            let Some(machine) = machine else { return };
            println!("SLOW START. Every process of the browser:");
            println!("born, ms   last seen, ms   work, ms   process");
            let mut lives: Vec<_> = lives.into_iter().collect();
            lives.sort_by(|(_, one), (_, other)| one.born.total_cmp(&other.born));
            for (process, Life { born, seen, work }) in lives {
                println!("{born:8.0}   {seen:13.0}   {work:8.0}   {process}");
            }
            println!("The machine after 6 s:\n{}", text(machine));
            println!(
                "The machine once the page is drawn:\n{}",
                text(run(MACHINE))
            );
            println!("The engine once the page is drawn:\n{}", text(run(ENGINE)));
            println!("Windows, last 60 s:\n{}", text(run(EVENTS)));
        });
        let result = wait();
        drop(end);
        result
    })
}

fn run(script: &str) -> Child {
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("PowerShell starts")
}

fn text(script: Child) -> String {
    let output = script.wait_with_output().expect("PowerShell answers");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}
