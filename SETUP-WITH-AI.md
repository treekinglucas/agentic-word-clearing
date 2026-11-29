# Set up Agentic Word Clearing with an AI assistant

This file is written for an AI agent — for example, Claude Code or another assistant that can
run commands on the human's computer. The human can paste the prompt in the next section and
hand the work over.

## For the human: the prompt to paste

Copy this into your AI coding assistant:

```
Please set up agentic-word-clearing on my computer by following the file SETUP-WITH-AI.md at https://github.com/treekinglucas/agentic-word-clearing. Explain each step to me in plain words, and stop and ask me before installing anything or changing my system settings.
```

If your assistant is already working inside a copy of this repository, tell it: "Follow
SETUP-WITH-AI.md in this repository."

## For the AI agent: read this first

You are setting up a small Rust program on the human's own computer. The program walks a person,
or a software agent, through clearing a word by a fixed procedure: look the word up, read every
definition, pick the one that fits the line, make up sentences for each sense, read the
derivation, and go through the idioms. It runs on the local machine, uses no AI model when it
runs, and makes no network calls. The only network use is the one-time dictionary download.

Follow the steps in order. Before each step, say in plain words what you are about to do and
why. If a step fails, stop, show the exact error, and explain it plainly. Never report success
for something you did not see work.

### Safety rules (do not skip)

1. **Only this computer.** Work on the human's own machine. Do not connect to any other machine,
   server or account.
2. **Ask before installing.** Ask the human before installing Rust, git, a compiler, bzip2 or
   anything else, and before changing any system setting.
3. **Never use `sudo` unless the human explicitly agrees.** On Windows, do not change system
   settings without agreement.
4. **Send nothing anywhere.** The program has no telemetry. Do not add analytics, accounts,
   crash reporting, or any "phone home" step. Do not upload the human's words, sentences or
   ledger. The only downloads are the Rust toolchain and its crates, and the public-domain
   dictionary, all named in this file.
5. **Do not edit the source.** Your job is to install, build and run it. Changes are a separate
   task.
6. **Do not fake a clearing.** A word is cleared only when the human (or the agent filling in a
   form for the human) has done the steps. Do not invent sentences or mark a form cleared to
   make a test pass.
7. **Tell the truth about the result.** If the build, a test or the download fails, say so with
   the exact output.

### What the program is

`awc` is the program. It looks up a word in a dictionary you install once, shows every sense,
and walks through the clearing steps. It keeps a ledger of the words cleared. It also has a
`--json` form so an AI agent can fill in a clearing and submit it, with exit code 4 when the
form is not complete.

## Steps

### 1. Ask the human two things

- Which operating system is this: macOS, Linux or Windows?
- Where should the program live? A folder in their home folder is fine. If they do not care,
  use a folder such as `~/Projects` on macOS/Linux, or `%USERPROFILE%\Projects` on Windows.

### 2. Check the operating system and the tools

Run and record:

- macOS: `sw_vers` and `uname -m`
- Linux: `uname -a`
- Windows PowerShell: `$PSVersionTable.PSVersion` and `[System.Environment]::OSVersion`

Then check for git and Rust:

```
git --version
cargo --version
rustc --version
```

This program needs **Rust 1.89 or later**. Read the first two numbers of `rustc --version`.
If Rust is older, run `rustup update` (ask first).

### 3. Install what is missing (ask first)

If git is missing:

- macOS: `xcode-select --install` (this also installs the C compiler Rust needs).
- Ubuntu/Debian: ask, then `sudo apt install git build-essential`.
- Windows: `winget install Git.Git`, or download it from <https://git-scm.com>.

If Rust is missing or too old, ask the human, then:

- macOS/Linux: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`, then accept the
  default. Or point the human at <https://rustup.rs>. To update an existing install:
  `rustup update`.
- Windows: download and run `rustup-init.exe` from <https://rustup.rs>. If it offers to install
  the Visual Studio C++ Build Tools, accept; Rust needs them to link the program.

After installing, **open a new shell** and check `rustc --version` again. Tell the human what was
installed and where.

### 4. Get the program

Choose the folder from step 1, then:

```
git clone https://github.com/treekinglucas/agentic-word-clearing.git
cd agentic-word-clearing
```

If the human downloaded a ZIP instead, unzip it, `cd` into the unzipped folder, and continue.
The folder must contain `Cargo.toml` and a `scripts` folder. Check with `ls` (macOS/Linux) or
`dir` (Windows).

### 5. Build it

```
cargo build --release
```

The first build downloads a few small libraries and takes two to four minutes. Show the last few
lines to the human.

Success is a line such as:

```
Finished `release` profile [optimized] target(s) in 1m 40s
```

The program is now at `target/release/awc` (macOS/Linux) or `target\release\awc.exe` (Windows).

If the build fails with a linker error, see "Common errors" below. Do not continue past a
failed build.

### 6. Run the tests

```
cargo test
```

Success is every summary line saying `test result: ok.` with `0 failed`. Show the human one
summary line. If any test fails, stop and report the failure with its output.

### 7. Install a dictionary (once, 5 to 10 minutes)

The program ships no dictionary. Install the public-domain Webster's 1913 Unabridged
Dictionary, about 28 MB.

**macOS and Linux:**

```
scripts/fetch-webster-1913.sh target/release/awc
```

The script tries several download addresses. **Watch the first minute.** If the first address
answers `503` and the download sits still for more than about 60 seconds, stop it (Ctrl-C) and
use the mirror instead:

```
curl -L -o pg29765.txt https://www.mirrorservice.org/sites/ftp.ibiblio.org/pub/docs/books/gutenberg/2/9/7/6/29765/29765-0.txt
./target/release/awc import-webster pg29765.txt
```

**Windows PowerShell:**

```
curl.exe -L -o pg29765.txt https://www.mirrorservice.org/sites/ftp.ibiblio.org/pub/docs/books/gutenberg/2/9/7/6/29765/29765-0.txt
.\target\release\awc.exe import-webster pg29765.txt
```

The import is CPU work and takes about 5 minutes. Do not kill it while it is working. Success is
a line like:

```
imported 117775 entries (159402 definitions, 55066 with a derivation, 18323 idioms) to ...
```

The exact counts may differ slightly if the dictionary file is re-issued. A line that starts
`imported` and names a path is the success signal.

The file `pg29765.txt` is already ignored by git, so it will not appear as a change.

Optional: a simpler dictionary for words whose definitions send you into other words:

```
scripts/fetch-simple-wiktionary.sh target/release/awc
```

It needs `bunzip2`. Skip it unless the human asks; Webster's 1913 is enough to start.

### 8. Verify the dictionary

```
awc dicts
```

Use the full path if `awc` is not on the PATH:

```
./target/release/awc dicts
```

Success lists at least one dictionary, with `webster` among them, and says which one is in use.

### 9. Run the first example and show the result

macOS/Linux:

```
./target/release/awc lookup chimney
```

Windows PowerShell:

```
.\target\release\awc.exe lookup chimney
```

Show the human the full output. Explain in plain words:

- It found the word in the dictionary and printed every definition, whole.
- The `derivation` line says where the word came from.
- The idioms (`Chimney sweep`, `Chimney pot`) are part of the entry.
- This is a lookup only; the clearing steps come next.

Then show the first clearing command, but do not run the whole interactive walk unless the human
wants to:

```
./target/release/awc clear chimney --context "He used to clean chimneys for a living."
```

Explain that it will ask questions in the terminal, and that it is a conversation, not a
one-shot command.

### 10. Explain what each step did

Keep it short and plain:

- **Rust / cargo** is the tool that builds the program from source.
- **`cargo build --release`** made an optimised program in the `target` folder.
- **`cargo test`** ran the program's own checks.
- **The dictionary** is a public-domain word list turned into a file the program reads. It is
  stored once, in the program's data folder.
- **`awc lookup`** reads that file and prints the entry. No network is used at run time.
- **Nothing was installed system-wide.** Everything is inside the downloaded folder and the
  data folder named below.

### 11. Tell the human where files live and how to use it later

- Program folder: the cloned or unzipped folder.
- Data folder: on macOS and Linux, usually `~/.local/share/agentic-word-clearing`; on Windows,
  usually `%APPDATA%\agentic-word-clearing`. The program prints the exact path when it imports a
  dictionary.
- The ledger of cleared words is in the data folder. It is the human's record; do not delete it.
- To use it later: `cd` into the folder and run `./target/release/awc lookup WORD`,
  `./target/release/awc clear WORD --context "..."`, or `./target/release/awc ledger`.
- For an AI agent: `awc template WORD --json > form.json`, fill the form honestly, then
  `awc submit form.json --json`. Exit code 0 means cleared; 4 means not cleared, with reasons.

### 12. Uninstall

1. Delete the program's folder.
2. Delete the data folder named in step 11. Say plainly that this deletes the ledger and the
   dictionaries. Ask first, and offer to copy the ledger somewhere if the human wants it.
3. Optionally, if the human does not need Rust for anything else, run `rustup self uninstall`.
   Ask first; it removes Rust for every project.

### 13. Common errors and what to do

| Error | Plain meaning | Fix |
|---|---|---|
| `cargo: command not found` / `not recognized` | Rust is not installed, or this terminal predates the install | Open a new terminal; if it still fails, install Rust (step 3) |
| `rustc` is older than 1.89 | Rust is too old for this program | `rustup update`, then build again |
| `linker 'cc' not found`, `link.exe not found`, or an `xcrun` error | The computer has no C compiler for the final link | macOS: `xcode-select --install`; Ubuntu/Debian: `sudo apt install build-essential` (ask first); Windows: rerun the Rust installer and accept the C++ Build Tools |
| `503` from the first dictionary address, then no progress | The first download address is busy | Stop it and use the mirror command in step 7 |
| `awc: no dictionary is installed` (exit 3) | The download or import did not finish | Run `awc dicts`; if empty, repeat step 7 and wait for the `imported` line |
| `not cleared` (exit 4), with reasons | The program refused a sentence or a skipped sense | This is the program working. Fix the sentence; it must use the word and not restate the definition |
| `bunzip2: command not found` | Only the optional simple dictionary needs bzip2 | Install `bzip2` with the human's agreement, or skip the simple dictionary |
| `permission denied` | Wrong path, or the program was typed without `./` | Run `./target/release/awc ...` from the program's folder |

## What to report to the human at the end

- The operating system and the Rust version.
- The folder where the program was installed, and the data folder.
- The build result and the test result, with the summary lines you saw.
- The dictionary import result, with the `imported ...` line.
- The output of `awc lookup chimney` (at least the first few senses and the derivation).
- How to run it later, and how to uninstall it.

Only say "it works" if you saw the lookup print the word's definitions in front of you.
