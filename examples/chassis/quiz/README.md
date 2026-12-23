# Quiz

A short multiple-choice quiz whose questions live in the resource file: the question number and a
progress bar, the question, four answer radio buttons, and a **Next** button. The last question
shows the score in an alert.

```sh
cargo run -p chassis-quiz
```

Or open `examples/chassis/quiz/Cargo.toml` in Chassis and press **F5**.

| | |
|---|---|
| Form | `Main` (`generated::ids::forms::MAIN`) |
| File | `QUESTIONS` (`generated::ids::files::QUESTIONS`), text: `question\|correct\|answer 1\|answer 2\|answer 3\|answer 4` |
| Strings | `NEXT`, `FINISH`, `PROGRESS`, `SCORE_TITLE`, `SCORE_MESSAGE`, `PLAY_AGAIN` (`generated::ids::strings`) |
| Handler | `on_next_clicked` in `src/forms/main.rs`, which scores the answer and shows the next question |

## What it exercises

**Chassis**

- A file resource, `QUESTIONS`, and string resources used as data, both loaded by ID
- Radio buttons, a progress bar, labels, and a button on a form
- The default handler for a button: `on_next_clicked`
- `chassis generate` and `chassis check`, which keep `src/generated/` in step with the form and the handler
- Run (F5)

**Pushrod**

- `RadioButton` (siblings form one group), `ProgressBar`, `Text`, and `Button` widgets
- `FormFile::from_bytes`, `Engine::load_form`, and the resource tables
- `AlertExt::alert`, for the score
- `Engine::on_click`, wired by the generated `main_wiring::wire`
- Driving the window with `Engine::dispatch` on the headless backend (`tests/quiz.rs`)

## Files

- `quiz.prsc`: the resource file, with the form, the questions, and the strings.
- `src/forms/main.rs`: the handler, the only code written by hand in the form.
- `src/app.rs`: loads the form and questions, shows a question, and scores a click on Next.
- `src/generated/`: written by Chassis; never edit it. Regenerate with
  `cargo run -p pushrod-chassis -- generate examples/chassis/quiz`.
- `examples/make_resources.rs`: made the first version of `quiz.prsc`; the project is maintained in
  Chassis since.
- `tests/quiz.rs`: answers the quiz through `Engine::dispatch` and checks the progress and score.

The mockup is `docs/mockups/chassis-example-quiz-1.png`. All text is fictional. Golden screenshots
need an SDL display and are not yet part of this example.
