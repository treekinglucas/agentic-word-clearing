# Set up Agentic Word Clearing by hand

This guide is for someone who has never used a terminal. You will install one tool (Rust),
download the program, build it, download a dictionary once, and clear your first word. It takes
about 20 minutes, and most of that is waiting for the dictionary to download and install.

If you would rather let an AI assistant do it, use [SETUP-WITH-AI.md](SETUP-WITH-AI.md) instead.

## 1. What a terminal is

A terminal is a text window where you type a command and press Enter. The command runs on your
own computer. That is all it is: a place to type instructions instead of clicking buttons.

You will copy one line at a time from this page, paste it into the terminal, and press Enter.
Wait for the line to finish before you paste the next one. Some steps take several minutes.

How to paste into the terminal:

- **Mac:** Command-V.
- **Windows (PowerShell or Git Bash):** Control-V, or right-click inside the window.
- **Linux:** Control-Shift-V (plain Control-V often does something else in a terminal).

Words used in this guide:

- **Command:** a line of text you type and run.
- **Folder** and **directory** mean the same thing.
- **Path:** the address of a file or folder, such as `target/release`.
- **`cargo`:** the Rust building tool. It turns the program's source code into a program your
  computer can run.
- **Dictionary file:** a file of word definitions the program reads. It is not part of the
  program; you download it once.

If a command asks for your password, type it and press Enter. Nothing appears on screen while
you type a password. That is normal.

## 2. Open the terminal

- **Mac:** open Finder, then Applications, then Utilities, then Terminal. Or press Command-Space,
  type `Terminal`, and press Enter.
- **Windows:** open the Start menu, type `PowerShell`, and press Enter. Use PowerShell, not the
  old Command Prompt. (The two small download scripts are shell scripts; this guide gives
  PowerShell commands that do the same job, so you do not need Git Bash.)
- **Linux:** press Control-Alt-T, or open your applications menu and choose Terminal.

Keep the window open. You will use it for every step.

## 3. Install Rust

This program needs Rust 1.89 or later. Rust is the tool that builds it. You install Rust once.

First, check whether it is already there:

```
rustc --version
```

What success looks like: a line such as `rustc 1.89.0 (abcdef 2025-01-01)`. The first two
numbers must be at least 1.89. If they are lower, update Rust:

```
rustup update
```

If you see `command not found`, `not recognized`, or a similar message, install Rust:

- **Mac and Linux:** run this line. It downloads the small official installer from rustup.rs and
  runs it.

  ```
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

  When it asks, press Enter to accept the default installation. If you would rather read the
  instructions first, open <https://rustup.rs> in a browser and follow them there.

- **Windows:** open <https://rustup.rs> in a browser, download `rustup-init.exe`, and run it.
  Press Enter to accept the default. If it says the Visual Studio C++ Build Tools are missing,
  let it install them or follow the link it gives; that is the compiler Rust needs on Windows.

After installing, **close the terminal and open a new one**. A new window is needed so it can
find the new tool. Then check again:

```
cargo --version
```

## 4. Get the program

Pick one of these two ways.

**Way A — download a ZIP (easiest if you do not have git):**

1. Open <https://github.com/treekinglucas/agentic-word-clearing> in a browser.
2. Click the green **Code** button, then **Download ZIP**.
3. Unzip the file. On a Mac, double-click it. On Windows, right-click it and choose
   **Extract All**.
4. A folder appears, usually named `agentic-word-clearing-main`.

**Way B — use git:**

```
git clone https://github.com/treekinglucas/agentic-word-clearing.git
```

Now go into the program's folder. In the command below, replace the name with the folder you
actually have:

```
cd agentic-word-clearing
```

`cd` means "change directory": go into that folder.

Check that you are in the right place:

- **Mac and Linux:** `ls`
- **Windows:** `dir`

You should see `README.md`, `Cargo.toml`, and folders named `src`, `scripts` and `tests`.
If you do not, use `cd` again with the correct folder name.

## 5. Build it

```
cargo build --release
```

This turns the source code into a program. The first build takes about two to four minutes and
downloads a few small libraries from the Rust package registry. You will see lines beginning
`Compiling`, then a final line.

What success looks like:

```
Finished `release` profile [optimized] target(s) in 1m 40s
```

The program is now at `target/release/awc` on Mac and Linux, or `target\release\awc.exe` on
Windows. `awc` is the program's short name.

If the build stops with an error about a linker or `cc`, your computer is missing a C compiler.
The fix is in the Troubleshooting section below.

## 6. Check it (optional, about one minute)

```
cargo test
```

This runs the program's own tests. You will see many lines, ending with a summary.

What success looks like: every summary line says `test result: ok.` and `0 failed`.

If any test fails, stop and read the Troubleshooting section. Do not use a build that failed its
tests.

## 7. Download a dictionary (once, about 5 to 10 minutes)

The program does not contain a dictionary. It uses Webster's 1913 Unabridged Dictionary, which
is public domain (its copyright has expired) and about 28 MB. You download it once and turn it
into the program's dictionary file.

**Mac and Linux:**

```
scripts/fetch-webster-1913.sh target/release/awc
```

**Windows PowerShell:**

```
curl.exe -L -o pg29765.txt https://www.mirrorservice.org/sites/ftp.ibiblio.org/pub/docs/books/gutenberg/2/9/7/6/29765/29765-0.txt
.\target\release\awc.exe import-webster pg29765.txt
```

On Mac and Linux, the script tries several download addresses. If the first one answers with a
`503` error and the download sits still for more than a minute, press Control-C (that stops the
program safely), then use the mirror instead:

```
curl -L -o pg29765.txt https://www.mirrorservice.org/sites/ftp.ibiblio.org/pub/docs/books/gutenberg/2/9/7/6/29765/29765-0.txt
./target/release/awc import-webster pg29765.txt
```

The import takes several minutes and prints a line like this when it is done:

```
imported 117775 entries (159402 definitions, 55066 with a derivation, 18323 idioms) to ...
```

That line is success. The dictionary is now in the program's data folder; you never download it
again.

Optional: a simpler dictionary, for words whose definitions send you into other words.

```
scripts/fetch-simple-wiktionary.sh target/release/awc
```

That one needs `bunzip2` (it comes with bzip2). It is optional; skip it if you are not sure.

## 8. Your first lookup

Stay in the program's folder.

**Mac and Linux:**

```
./target/release/awc lookup chimney
```

**Windows PowerShell:**

```
.\target\release\awc.exe lookup chimney
```

What success looks like: the word `CHIMNEY`, every definition with a number, a `derivation`
line (where the word came from), and a list of idioms such as `Chimney sweep`.

That is a real lookup from the dictionary you installed. It shows every sense, because clearing
a word means working through all of them, not just the one you think you need.

## 9. Clear your first word

```
./target/release/awc clear chimney --context "He used to clean chimneys for a living."
```

On Windows, use `.\target\release\awc.exe` instead.

This is a conversation in the terminal. It shows a definition, asks you to type the line you met
the word in, asks which definition fits that line, and asks you to make up sentences using the
word with that meaning. The source says this can take ten or more sentences. Then it goes
through the other definitions, the derivation and the idioms.

There is no timer and no score. The program refuses a sentence that does not use the word, a
definition said back, or a copied line, and tells you why. That refusal is the program working,
not an error.

See what you have cleared:

```
./target/release/awc ledger
```

## 10. Use it for real

- Look up a word: `awc lookup WORD`
- Clear a word with the line you met it in: `awc clear WORD --context "the sentence"`
- List the words in a text you have not cleared: `awc find some-text.txt`
- List the installed dictionaries: `awc dicts`

The full command list is in the README.

## 11. Where your files live

- The program and its source are in the folder you downloaded.
- Your ledger and dictionaries are in the program's data folder. On Mac and Linux it is usually
  `~/.local/share/agentic-word-clearing`. On Windows it is usually
  `%APPDATA%\agentic-word-clearing` (the program prints the exact path when it installs a
  dictionary). The `~` means your home folder.
- Nothing was installed system-wide. No account, no telemetry, no network calls after the
  one-time dictionary download.

## 12. Troubleshooting

**`cargo: command not found`, or `rustc` is older than 1.89.**
Rust is not installed, the terminal predates the install, or Rust is too old. Close the terminal,
open a new one, and run `rustc --version`. If it is missing, install Rust (step 3). If it is too
old, run `rustup update`. Then build again.

**The dictionary download stops at `503` and seems to sit still.**
The first download address is busy. Press Control-C, then run the mirror commands in step 7.
If the connection drops partway, run the same `curl` command again with `-C -` added after
`curl` (for example `curl -C - -L -o pg29765.txt ...`); it continues where it stopped.

**`awc: no dictionary is installed` (exit code 3).**
The dictionary download or import did not finish. Run `awc dicts` to see what is installed. If
the list is empty, repeat step 7 and wait for the `imported ... entries` line.

**`awc submit` or `awc clear` says the word is not cleared (exit code 4).**
This is not a crash. The program refused one or more sentences and prints the reasons. A
sentence must use the word itself, must not be the definition said back, and must not be a
copied line. Write a real sentence about your own day. The default asks for 3 sentences per
definition; the source says keep going until the meaning is clear.

**`bunzip2: command not found` when fetching the simple dictionary.**
Only the optional simple dictionary needs it. On Ubuntu or Debian, ask before using `sudo`, then
run `sudo apt install bzip2`. On a Mac it is already installed. Or skip the simple dictionary;
Webster's 1913 is enough to start.

**`permission denied` when you run the program.**
You are probably in the wrong folder, or you typed the program's name without `./`. Use exactly
`./target/release/awc lookup chimney` from the program's folder.

## 13. How to uninstall

1. Delete the program's folder. That removes the program and its source.
2. Delete the data folder named in step 11. It holds your ledger and the downloaded dictionaries.
   On Mac and Linux, open your home folder, then `.local`, then `share`, then
   `agentic-word-clearing`, and delete that folder. On Windows, open `%APPDATA%` and delete
   `agentic-word-clearing`. Deleting the ledger deletes the record of the words you cleared;
   export or copy it first if you want to keep it.
3. If you also want to remove Rust, run `rustup self uninstall`. Only do this if you do not need
   Rust for another project.

There is no system service, no login item, and no other hidden folder.
