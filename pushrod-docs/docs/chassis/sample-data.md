---
sidebar_position: 6.5
title: Sample data
description: Chassis fills a List View or Table View from a CSV or JSON file while you design, generates fictional sample files, and ships the rows only when you ask.
---

# Sample data

A list or table is normally empty until your application runs, so column widths and row heights are guesses. Give it a **sample-data file** and Chassis fills it on the design surface.

![The Chassis window with a Table View selected: the table on the design surface shows eight fictional rows under Name, City, and Email; the inspector's Sample Data section lists Sample file, sample-data/peopletable.csv, an unticked Ship with app box, and the Data row's Generate sample... button](/img/screenshots/chassis-sample-data.png)

## The settings

Select a **List View** or **Table View** and open **Sample Data** in the [inspector](./inspector.md).

| Row | What it does |
|---|---|
| **Sample file** | A `.csv` or `.json` file, as a path inside the project folder, such as `sample-data/people.csv`. Empty shows no sample rows. A file that does not exist, cannot be read, or is outside the folder is refused. |
| **Ship with app** | Ticked, the built application shows the rows too. Off by default. |
| **Data** | **Generate sample...** writes a new file of fictional values for the table's columns into `sample-data/` and uses it. It never overwrites a file. |

Each change is one **Undo** step. Undo does not delete a generated file.

## The files

A **CSV** file's first line is a header. Quote a field that holds a comma, a quote, or a line break (`"Anytown, North"`).

```text
Name,City,Email
Jane Doe,Springfield,jane.doe@example.com
John Doe,Anytown,john.doe@example.com
```

A **JSON** file is an array of objects (keys are the column titles), of arrays, or of plain values:

```json
[
  { "Name": "Jane Doe", "City": "Springfield" },
  { "Name": "John Doe", "City": "Anytown" }
]
```

- When the header names every column of the table (ignoring case), each value goes to its column by title. Otherwise values fill the columns by position.
- A List View shows the first column. With no file it shows its own `items`.
- Up to 200 rows are read, 200 characters a cell, from a file of at most 1 MiB.

Use fictional values only, such as `Jane Doe` and `jane.doe@example.com`: the file is part of your project, and others may see it.

## What is shipped

```mermaid
flowchart LR
    file[sample-data/people.csv] --> surface[Design surface]
    file -->|only with Ship with app| prsc[sample_rows in the .prsc file]
    prsc --> app[Built application]
```

The built application embeds the resource file, not your project's other files. So the sample file is **not** shipped. With **Ship with app** ticked, Chassis copies the rows into the widget's `sample_rows` property in the `.prsc` file, and copies them again each time you save. **Run** saves first when the file has changed since, so the application never starts with old rows from a file you edited elsewhere. If the file cannot be read at save time, the status bar says so and the earlier rows are kept. Unticking removes them.

## Trees and live data

Pushrod has no tree widget yet, so sample data covers lists and tables. Rows from a live data source will come with data-aware binding.
