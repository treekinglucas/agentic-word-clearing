# Agentic Word Clearing

**Agentic Word Clearing — a Neo-Animism project by Lucas Cavazos.**

## Keeping Scientology Working

One: Having the correct technology.
Two: Knowing the technology.
Three: Knowing it is correct.
Four: Teaching correctly the correct technology.
Five: Applying the technology.
Six: Seeing that the technology is correctly applied.
Seven: Hammering out of existence incorrect technology.
Eight: Knocking out incorrect applications.
Nine: Closing the door on any possibility of incorrect technology.
Ten: Closing the door on incorrect application.

(L. Ron Hubbard, HCO Policy Letter of 7 February 1965, Keeping Scientology Working Series 1)

This program serves KSW (Keeping Scientology Working) .2 (Knowing the technology).

A small program that walks a person, or a software agent, through clearing a word: finding it in a dictionary and working with each definition until the word is fully understood. It runs on your own machine. It makes no network calls when it runs and uses no AI model.

The procedure is L. Ron Hubbard's. It is described in *The Scientology Handbook*, chapter "The Technology of Study", section "Clearing Words" (https://www.scientologyhandbook.org/study/chapter1.htm), and, in a version for younger students, in *Learning How to Learn*, pages 138 to 143. Read the source. This program follows it; it does not replace it, and the wording below is ours, not his.

> "A misunderstood word will remain misunderstood until one clears the meaning of the word." (L. Ron Hubbard, *The Scientology Handbook*, "Clearing Words")

## Start here

**Recommended: let your AI set it up.** Paste this into an AI coding assistant (Claude Code, or
any AI that can run commands on your computer):

```
Please set up agentic-word-clearing on my computer by following the file SETUP-WITH-AI.md at https://github.com/treekinglucas/agentic-word-clearing. Explain each step to me in plain words, and stop and ask me before installing anything or changing my system settings.
```

**Prefer to do it yourself?** Follow [SETUP-BY-HAND.md](SETUP-BY-HAND.md) — about 20 minutes,
most of it the one-time dictionary download and install.

You need a Mac, Linux or Windows computer and internet for the one-time download (Rust, three
small libraries, and the public-domain dictionary); after that the program runs offline.

## What it does, in the order of the source

1. Looks the word up and shows every definition, whole.
2. Asks for the line you met the word in, has you pick the definition that fits it, and has you make up sentences using the word with that meaning until you have a clear idea of it. The source says this "could require ten or more sentences." A sentence must hold the word itself. "Likely" is not "like"; it is another word with its own entry, and so are "likes", "liked" and "lanterns".
3. Does the same for each other definition. Definitions the dictionary labels technical, obsolete or archaic are passed over unless your line uses the word that way.
4. Shows the derivation, where the word came from, for you to read and clear.
5. Takes you through the phrases and idioms the dictionary lists for the word, each one, with sentences that hold the phrase as printed.
6. Shows the usage notes and synonyms for you to clear.
7. When a word inside a definition is not understood, clears that word at once by the same steps, then returns to the definition.

Each word you clear is added to a ledger file on your machine.

## About the books

The books are not included, to respect their copyright. If you already have your own copy, use it.

Where to get them, in this order:

1. **Bridge Publications**, the official publisher. This is the best place to get new books, and buying there supports the Church. https://www.bridgepub.com · 1-888-885-5005 · info@bridgepub.com
2. **Your local Church of Scientology bookstore.** Most churches sell the books.
3. **If money is truly tight**, used printed copies are sold on secondary markets such as eBay and Amazon, often for about the price of a coffee. Buying a used printed copy is legal. If you can afford it, please buy new from Bridge or your local church.

This software is free. We sell nothing, and earn no commission or referral from Bridge, eBay, Amazon or anyone else. We built it to lower the barriers to the technology: for people far from a church, people without a supervisor nearby, and people short on money.

## Use cases

*The examples use the program's short name, `awc`. If your shell does not find it, use the full path from SETUP-BY-HAND.md, such as `./target/release/awc`.*

- **An agent that has gone confused.** It stops at the word it went past, clears it here by the steps (every sense, sentences, derivation, idioms) and goes back to where it was, instead of producing on top of a misunderstood word. It helps because the agent fixes the cause instead of guessing again. Example: `awc template confuse --json`
- **An agent starting a new post or task.** Before it acts it clears the key words of its instructions, so it does what was meant, not what it guessed. It helps because the instructions are read the way they were written. Example: `awc find instructions.txt`
- **A student on course.** Picks a dictionary up front (simple for most words, full when the purpose needs it), clears the word, and keeps a ledger of what was cleared. It helps because the student can see what has been cleared and return to it. Example: `awc clear run --context "Run the machine for ten minutes."`
- **A supervisor or word clearer.** Checks a student's ledger: real sentences, every sense done, the derivation found. It helps because the check is a file, not a memory. Example: `awc ledger --user student`
- **A program builder.** Another agent harness calls `awc` before it runs any command, so the commands' words are cleared first. It helps because every automated action starts from cleared words. Example: `awc find commands.txt`

**Everyday uses**

- **You are reading a manual or a contract and hit a word you are not sure of.** Look it up and read every sense before you act. It helps because a misunderstood word in a manual can cost you a repair or a job. Example: `awc lookup torque`
- **You are helping a student or a child with schoolwork.** Use a simple dictionary first, then the full one when the purpose needs it. It helps because the student clears the word instead of skipping it. Example: `awc lookup fraction`
- **You are learning English.** Read the senses and the idioms for a common word, and make up your own sentences for each one. It helps because the phrases are part of the language, not extras. Example: `awc lookup through`
- **You are writing or editing.** Check every sense of a familiar word before you use it in a title or a contract. It helps because the familiar word is often the one that hides a second meaning. Example: `awc lookup set`

**Agent and automation uses**

- **An agent filling in a clearing form.** It prints the form, fills in the context, the senses, sentences and derivation, and submits it. It helps because the same steps are checked mechanically. Example: `awc template chimney --json > form.json`
- **An agent checking its own work before it reports done.** It scans the text it is about to send for words it has not cleared. It helps because unclear words are caught before the message leaves. Example: `awc find draft.txt`
## Safety protocols

- **Safety protocol KSW.1** (Having the correct technology): the steps are those of the source, named with the book and page; the program adds no step of its own.
- **Safety protocol KSW.2** (Knowing the technology): a word counts as cleared only when every sense, the derivation and the idioms are done.
- **Safety protocol KSW.8** (Knocking out incorrect applications): thin sentences, restated definitions and skipped senses are refused, with the reason.
- **Safety protocol KSW.9** (Closing the door on any possibility of incorrect technology): no AI model and no network inside the program; the same input always gives the same result.

## What it cannot do

It cannot tell whether your sentence uses the word with the right meaning. Only you can. It refuses what is plainly not a use of the word: a sentence without the word itself (a plural, a verb ending or a derived word such as "likely" for "like" does not count), a definition said back, a copied line, the same sentence with one word changed, or a sentence about the word ("the word lantern means..."). A sentence that passes these checks is not proof of understanding.

## Install

You need Rust 1.89 or later (https://rustup.rs).

```sh
cargo build --release
scripts/fetch-webster-1913.sh target/release/awc
```

The second line downloads Webster's 1913 Unabridged Dictionary (public domain; about 28 MB) from Project Gutenberg, once, and turns it into a dictionary file in your data folder. The dictionary is not part of this repository.

For a simpler dictionary, run one or both of these once (they need `curl` or `wget`, and `bunzip2` for the first):

```sh
scripts/fetch-simple-wiktionary.sh target/release/awc
scripts/fetch-wiktionary.sh target/release/awc
```

They are described under "Dictionaries" below.

## Use

```sh
awc lookup chimney
awc clear chimney --context "He used to clean chimneys for a living."
awc ledger
awc find some-text.txt
```

For an agent, every command takes `--json` and prints one JSON object:

```sh
awc template chimney --json > form.json     # the form for this word
# fill in context, fits, sentences, concept_clear, derivation_cleared, idioms, notes_cleared
awc submit form.json --json                 # exit 0 when cleared, 4 with reasons when not
```

Exit codes: 0 done; 2 a mistake in the command; 3 no dictionary installed; 4 not cleared, with the reasons; 5 a problem with a file.

## Your own dictionaries

Webster's 1913 is large and old. The source advises a simple, good dictionary whose definitions do not send you off into many other words. You can add any dictionary you have the right to use: write it as one JSON object per line in the format in `docs/DICTIONARY-FORMAT.md`, put the file in the `dict` folder of your data folder, or name it with `--dict FILE`. The installed dictionaries are ranked simplest first (see "Dictionaries" below); the one you choose supplies the senses and the others supply a derivation when it has none. With `--dict FILE`, the first file named supplies the senses.

**Recommended dictionary:** the Oxford Student's Dictionary or the Oxford Children's Dictionary (Oxford University Press). Both are simple and good, the kind the source advises. They are copyrighted and are not included: use a copy you own. We sell nothing and earn no commission from Oxford or anyone else.

Known limits of the Webster file: Greek letters in derivations were dropped by its transcribers, so some derivations stop at "Gr."; the book's phrases are found by their printed form, so a few may be missed or split; and in a few entries a note in brackets runs over a blank line and leaves a short closing fragment at the head of the first definition (for example, GROVE). Look at a printed dictionary when in doubt.

## Dictionaries (simple to full)

The source says to use a simple, good dictionary, and, when a clearing keeps sending you into other words, to get a simpler one: "if you find yourself spending a lot of time clearing words within definitions of words, you should get a simpler dictionary." (L. Ron Hubbard, *The Scientology Handbook*, "Clearing Words", step 7.) So the program ranks the dictionaries it has and lets the student choose one up front.

| Rank | Dictionary | Licence |
|---|---|---|
| 1, simplest | Simple English Wiktionary | CC BY-SA 4.0 |
| 2 | your own dictionary file, e.g. an Oxford Student's Dictionary | your copy, its licence |
| 3 | English Wiktionary (via kaikki.org) | CC BY-SA 4.0 |
| 4, fullest | Webster's 1913 | public domain |

`awc dicts` lists what is installed, simplest first, and shows the one in use. Pick one with `awc clear run --use simple`, or `--use wiktionary`, `--use webster`, or the file name of any dictionary in your data folder. The choice can be kept in `awc-config.json` as `"dictionary": "simple"`. Without a choice, the simplest installed dictionary is used.

Two dictionaries are fetched and imported once by the install scripts:

- `scripts/fetch-simple-wiktionary.sh` downloads the Simple English Wiktionary dump and runs `awc import-simple-wiktionary`. The definitions are the work of the Simple English Wiktionary contributors and are used under CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/); the attribution is printed by the import and written beside the file as `<name>.LICENSE.txt`.
- `scripts/fetch-wiktionary.sh` downloads the English Wiktionary data (kaikki.org JSONL, more than 2 GB) and runs `awc import-wiktionary`. The definitions and etymologies are the work of the English Wiktionary contributors and kaikki.org, used under CC BY-SA 4.0; the attribution is printed and written beside the file. The importer also writes a small `wiktionary.derivations.jsonl` beside it, so the derivation step does not scan the whole dictionary for one word.

Neither file is part of this repository.

The Simple English Wiktionary gives no etymology for most words. The derivation step (step 4) then reads it from the next dictionary that has one: English Wiktionary first, then Webster's 1913, then any of your own files, and it prints which dictionary it came from, for example `--- derivation (from wiktionary.jsonl) ---`. The senses are always cleared from the dictionary you chose; only the derivation is taken from the fuller one.

When one clearing takes you into definitions for more words than the threshold (three by default, `word_chain_threshold` in the config), the program says so once, quotes the source's rule above, and offers the next simpler installed dictionary with the exact command, for example `awc clear run --use simple`. The ledger keeps every word already cleared; this word's own steps start again in the simpler dictionary.

## Settings

| Setting | Flag | Environment | Default |
|---|---|---|---|
| where your files are kept | `--data-dir` | `AWC_DATA_DIR` | `~/.local/share/agentic-word-clearing` |
| whose ledger | `--user` | `AWC_USER` | `default` |
| sentences needed per definition | `--min-sentences` | `AWC_MIN_SENTENCES` | 3 |
| sentences needed per idiom | `--min-idiom-sentences` | `AWC_MIN_IDIOM_SENTENCES` | 3 |
| the dictionary for the senses | `--use` | `AWC_USE` | the simplest installed |
| words inside definitions before the switch notice | (config file) | `AWC_WORD_CHAIN` | 3 |

The minimum is this program's floor, not the source's and not a target. The source gives no number: keep making sentences until the meaning is clear.

If the word you met is a plural, `awc` opens the entry of its singular, as the source's own example does ("chimneys", cleared as "chimney"). For any other form, look up the word the dictionary lists: for "trimmed", clear "trim".

## Privacy: no telemetry, ever

This software collects no data. No telemetry, no analytics, no tracking, no account, nothing about you or your machine is sent to us or anyone. It makes no network calls when it runs. The only downloads are the dictionary fetch scripts, which you run yourself, once, from Project Gutenberg and Wikimedia; nothing about you is sent. If you see a program sending data out, it is not from this project.

Found a bug? Tell us: open an issue on this repository with what you did and what happened. We read every report. We never ask for your private data.

## Credits and notice

The word-clearing procedure is the work of L. Ron Hubbard. This project is independent. It is not affiliated with, sponsored by or endorsed by the Church of Scientology or any related organization. See `NOTICE`.

Licence: MIT. See `LICENSE`.
