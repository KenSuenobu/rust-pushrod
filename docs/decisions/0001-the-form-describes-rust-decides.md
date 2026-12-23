# 1. The form describes, Rust decides

**Status:** proposed, 2026-12-22 · **Decided by:** Ken

## Problem

A form file holds what a window looks like. Several planned features would also put logic in it: behaviors without code ([#624](https://github.com/KenSuenobu/rust-pushrod/issues/624)), formulas in properties ([#919](https://github.com/KenSuenobu/rust-pushrod/issues/919)) and a flow editor ([#922](https://github.com/KenSuenobu/rust-pushrod/issues/922)). Each is useful alone. Together they make the form file a small programming language, and Pushrod the program that runs it, for as long as old files must still open.

Visual Basic and Delphi both let form logic and code logic mix. When something went wrong, it was hard to know where to look.

## Decision

**The form describes, Rust decides. A form may name a decision, but never contain one.**

- **In the form:** what is on the screen, how it is laid out, each widget's ID, and facts about one widget. An input mask, hidden password text and "at least 12 characters" are such facts, as they were in GEM.
- **By name:** the form can name a check, an action or a handler. Rust holds what it does.
- **In Rust:** everything that reacts, compares, calculates or acts. Closing a window is easy, but canceling can have consequences, so the form reports it and Rust decides.
- **Named looks** ("loading", "empty", "error") are described in the form. Rust chooses which one is shown.
- **Ready-made checks** are Rust, built into Pushrod. The form names one and gives its numbers. There is no "custom formula" among them.

Convenience belongs in the designer. Chassis may offer "close this form" or accept `=price * quantity`, as long as what it saves is Rust that the developer can read and change.

**Nothing fails quietly.** A name with nothing behind it stops the build. A form loaded while the program runs refuses to open and says which name is missing.

## Options not chosen

- **Logic in the form file.** The best case for it: a beginner gets a working Cancel button without writing code, as in Delphi, and forms can run in a browser with nothing compiled. It has real merit, and people who loved Visual Basic will ask for it.
- **Forms only as dialogs,** with main windows written in Rust. Smaller and easier to keep stable, but not the kind of tool Chassis is meant to be.

## What it costs

- In the browser, a form shows its layout, its looks and the ready-made checks. The rest runs once the project is built.
- A beginner meets Rust sooner. Code that Chassis writes has to be short and readable.
- Chassis must handle Rust that it wrote and someone then changed.

## What would change this decision

A feature people ask for that can't be had by letting Chassis write the Rust. One request isn't enough: the request has to show what the generated code can't do.

## Still open

- **Property bindings ([#222](https://github.com/KenSuenobu/rust-pushrod/issues/222))** store "this label shows that slider's value" in the form. Is that a fact, or a decision?
