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

The books are not included, to respect their copyright. Use the PDF copy you already have. If you don't have one, the official books are published by Bridge Publications: https://www.bridgepub.com · 1-888-885-5005 · info@bridgepub.com

This software is free. We sell nothing, and earn no commission or referral from Bridge or anyone else.

It works out of the box with Webster's 1913 (public domain), fetched by the install step; your own PDFs or dictionary files add the LRH dictionaries.

## Use cases

- **An agent that has gone confused.** It stops at the word it went past, clears it here by the steps (every sense, sentences, derivation, idioms) and goes back to where it was, instead of producing on top of a misunderstood word.
- **An agent starting a new post or task.** Before it acts it clears the key words of its instructions, so it does what was meant, not what it guessed.
- **A student on course.** Picks a dictionary up front (simple for most words, full when the purpose needs it), clears the word, and keeps a ledger of what was cleared.
- **A supervisor or word clearer.** Checks a student's ledger: real sentences, every sense done, the derivation found.
- **A program builder.** Another agent harness calls `awc` before it runs any command, so the commands' words are cleared first.

## What it cannot do

It cannot tell whether your sentence uses the word with the right meaning. Only you can. It refuses what is plainly not a use of the word: a sentence without the word itself (a plural, a verb ending or a derived word such as "likely" for "like" does not count), a definition said back, a copied line, the same sentence with one word changed, or a sentence about the word ("the word lantern means..."). A sentence that passes these checks is not proof of understanding.

## Install

You need Rust 1.89 or later (https://rustup.rs).

```sh
cargo build --release
scripts/fetch-webster-1913.sh target/release/awc
```

The second line downloads Webster's 1913 Unabridged Dictionary (public domain; about 28 MB) from Project Gutenberg, once, and turns it into a dictionary file in your data folder. The dictionary is not part of this repository.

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

Webster's 1913 is large and old. The source advises a simple, good dictionary whose definitions do not send you off into many other words. You can add any dictionary you have the right to use: write it as one JSON object per line in the format in `docs/DICTIONARY-FORMAT.md`, put the file in the `dict` folder of your data folder, or name it with `--dict FILE`. Files are searched in name order; `--dict` files in the order given.

**Recommended dictionary:** the Oxford Student's Dictionary or the Oxford Children's Dictionary (Oxford University Press). Both are simple and good, the kind the source advises. They are copyrighted and are not included: use a copy you own. We sell nothing and earn no commission from Oxford or anyone else.

Known limits of the Webster file: Greek letters in derivations were dropped by its transcribers, so some derivations stop at "Gr."; the book's phrases are found by their printed form, so a few may be missed or split; and in a few entries a note in brackets runs over a blank line and leaves a short closing fragment at the head of the first definition (for example, GROVE). Look at a printed dictionary when in doubt.

## Settings

| Setting | Flag | Environment | Default |
|---|---|---|---|
| where your files are kept | `--data-dir` | `AWC_DATA_DIR` | `~/.local/share/agentic-word-clearing` |
| whose ledger | `--user` | `AWC_USER` | `default` |
| sentences needed per definition | `--min-sentences` | `AWC_MIN_SENTENCES` | 3 |
| sentences needed per idiom | `--min-idiom-sentences` | `AWC_MIN_IDIOM_SENTENCES` | 3 |

The minimum is this program's floor, not the source's and not a target. The source gives no number: keep making sentences until the meaning is clear.

If the word you met is a plural, `awc` opens the entry of its singular, as the source's own example does ("chimneys", cleared as "chimney"). For any other form, look up the word the dictionary lists: for "trimmed", clear "trim".

## Credits and notice

The word-clearing procedure is the work of L. Ron Hubbard. This project is independent. It is not affiliated with, sponsored by or endorsed by the Church of Scientology or any related organization. See `NOTICE`.

Licence: MIT. See `LICENSE`.
