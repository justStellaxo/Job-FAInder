<p align="center">
  <img src="packaging/windows/jobfinder.png" width="72" height="72" alt="">
</p>
<h1 align="center">JobFINDER</h1>
<p align="center"><strong>English</strong> &nbsp; · &nbsp; <a href="README.de.md">Deutsch</a></p>
<p align="center">
  Find jobs that fit. Track each application from the first draft to the interview.<br>
  Windows · Linux · macOS
</p>
<p align="center">
  <a href="#download"><strong>Download 0.5.0</strong></a> &nbsp; · &nbsp;
  <a href="#language">Language</a> &nbsp; · &nbsp;
  <a href="#a-day-with-jobfinder">Explore automation</a> &nbsp; · &nbsp;
  <a href="#run-the-latest-code">Run the latest code</a>
</p>

[![Five applications in a Hamburg design profile. Each job shows its status and next action or interview.](docs/images/desktop/applications.png)](docs/images/desktop/applications.png)

<p align="center">
  <sub>Development preview with sample data · <a href="docs/rundgang.md">See the 0.5.0 release (German)</a></sub>
</p>

## Language

The [current source build](#run-the-latest-code) opens in **English** by default. If your system’s preferred language is German, JobFINDER opens in **German**, including on Austrian and Swiss German systems.

Choose **System**, **English** or **Deutsch** on the welcome screen or under **Settings → Language**. The change applies immediately to every profile on this device and survives a restart. Choose **System** to follow your device again.

<details>
<summary>Where to find the switch and what changes</summary>

[![The language switch below the profile setup form with System selected.](docs/images/desktop/start.png)](docs/images/desktop/start.png)

In German, go to **Einstellungen → Sprache**. New templates and reports follow your choice. Existing notes, drafts, imported documents and original listings keep their wording. Changing languages leaves your searches, application history and job statuses intact.

</details>

## Download

The **0.5.0 pre-release** runs without a JobFINDER account. Its interface is in German. The language switch, redesigned desktop and background automation are available in the [source build](#run-the-latest-code).

| Platform | Package | After extracting the entire archive, open |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.5.0/JobFINDER-0.5.0-Windows-AMD64.zip) | `JobFINDER\jobfinder.exe` |
| Linux x86_64 | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.5.0/JobFINDER-0.5.0-Linux-x86_64.tar.gz) | `./JobFINDER/jobfinder` |
| macOS on Apple silicon | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.5.0/JobFINDER-0.5.0-Darwin-arm64.tar.gz) | `JobFINDER.app` |

For a first look, create a profile and choose **Start offline demo** (*Offline-Demo starten* in 0.5.0). Explore three sample jobs without an internet connection.

**Before upgrading**, close the app and [back up the entire data folder](docs/rust-desktop.md#wechsel-auf-050).

<details>
<summary>Upgrades, checksums and startup warnings</summary>

Upgrading from 0.4.0 or 0.4.1 does not create an automatic backup. When upgrading from 0.2.0 or 0.1.x, the first launch migrates the database. Those older versions can no longer open the migrated workspace.

The packages are unsigned. Windows may show a warning and macOS may block the first launch. Each archive has a matching SHA-256 file on the [release page](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.5.0).

</details>

<details>
<summary>Important precautions if you still use 0.1.2</summary>

- Fill in application forms manually. The old assistant may fill a form for a different title or miss unanswered questions or consent boxes. Check a submission block in the profile that started the application.
- If a profile is unreadable, even a backup marked successful may be unusable. Keep every profile. Close the app and preserve the entire data folder, including backups.
- Restart after changing profiles or removing a key. Otherwise Undo may restore old input.
- Turn off scheduled searches before changing keywords or deleting profiles. Retry a failed search only if its original providers may receive your current search terms.
- Check the title and employer before applying, especially when jobs share a URL.

</details>

## A day with JobFINDER

**46 listings checked. Three new. Two matches to review.**

Lea is looking for a product design role near Hamburg. She saves her search and enables it under **Settings → Automation**. The next morning, **Today** shows two matches and explains which skills each listing mentions.

[![Today shows two design jobs, how they match, and actions to ignore, save or prepare an application.](docs/images/desktop/today.png)](docs/images/desktop/today.png)

- **Choose what runs.** Enable searches individually across profiles. Optionally keep them running after the window closes, or start at sign-in on Windows.
- **Refine suggestions.** Turn on learning for a profile to let saved and ignored jobs influence future recommendations.
- **Prepare an application.** Start a cover letter and resume draft together. Review each claim and decide when to submit.
- **Keep track of replies.** Connect a local folder of EML files to identify job alerts, interview invitations and rejections. JobFINDER needs no mailbox password.

<p align="center">
  <a href="docs/images/desktop/results.png"><img width="49%" src="docs/images/desktop/results.png" alt="Filter results by role, distance and application status"></a>
  <a href="docs/images/desktop/schedule.png"><img width="49%" src="docs/images/desktop/schedule.png" alt="Upcoming interview and three follow-up tasks in date order"></a>
</p>
<p align="center">
  <a href="docs/automatik-rundgang.md">Six-screen tour (German)</a> &nbsp; · &nbsp;
  <a href="docs/rust-desktop.md#automatik-im-entwicklungsstand-nach-050">Automation guide (German)</a> &nbsp; · &nbsp;
  <a href="CHANGELOG.md">Changelog</a>
</p>

## Data and services

- **On your device.** Jobs, notes and documents live in your local profile. Keep backups and exported files in a secure place. They are unencrypted.
- **Online search.** Choose [public feeds](docs/feeds.md), [employer boards](docs/arbeitgeber.md) or [browser portals](docs/portale.md). The bundled SearXNG service runs on `127.0.0.1` and forwards search terms to search engines. The [search guide](docs/rust-desktop.md#stellen-finden) explains which providers receive what.
- **Optional AI.** Analyze listings, prepare interview questions and review [resume edits](docs/rust-desktop.md#lebenslauf-mit-ki-anpassen) with [local Glimmer](tools/glimmer/README.md) or a paid OpenAI API key. OpenAI requests include the job listing. Sharing the full resume, including any contact details in it, requires your consent. You choose which edits to accept.

<details>
<summary>Local Glimmer on Linux</summary>

Glimmer needs an NVIDIA GPU, a separate runtime and model weights. Since 0.5.0, the [24 GB setup](tools/glimmer/README.md#den-passenden-weg-finden) uses llama.cpp and DFlash-2 by default. It was tested on an NVIDIA L4. The vLLM setup for Blackwell GPUs [still needs hardware testing](docs/lokale-kipruefung.md).

</details>

## Run the latest code

JobFINDER is a native Rust desktop app built with egui and SQLite. Install current stable Rust and run this in the repository root.

```sh
cargo run --locked
```

For web search, [build SearXNG](packaging/searxng/README.md) so the debug app can find it under `dist/searxng/`, or enter the URL of a local JSON-enabled SearXNG instance in Settings.

<details>
<summary>Tests, development and packaging</summary>

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

In RustRover, open the repository and choose **JobFINDER (Debug)**. The [shared run configuration](.run/JobFINDER.run.xml) runs `cargo run --locked --bin jobfinder`.

Build on each target platform with CPython 3.12. On Windows, you can use `py -3.12` in place of `python`.

```sh
cargo build --locked --release
python packaging/searxng/build.py
python packaging/searxng/smoke.py
python packaging/bundle.py
```

The archive and checksum appear in `dist/`. The desktop app runs without Python. The Linux package includes five Python source files for the optional [Glimmer service](tools/glimmer/README.md). Install the runtime and model separately.

GitHub Actions tests the app and extracted packages on Windows and Linux. Start [macOS builds](.github/workflows/desktop.yml) separately. The same workflow’s `create_draft` option prepares an unpublished Windows and Linux pre-release using the version in `Cargo.toml`. Publish it manually. See [signing and notarization](docs/signierung.md) for local packages.

On a busy Windows machine, [quiet.ps1](packaging/windows/quiet.ps1) uses the lowest process priority and two build jobs.

</details>

<details>
<summary>Project map, test reports and previous versions</summary>

| Directory | Contents |
| --- | --- |
| `native/` | Desktop UI, search, ranking, storage, resumes, AI and browser integration |
| `packaging/` | Desktop packages and SearXNG service |
| `tools/glimmer/` | Optional local AI service for Linux and its tests |
| `docs/` | Guides, acceptance criteria and test reports, primarily in German |

- [Desktop manual](docs/rust-desktop.md) · [Automation and acceptance tests](docs/automatik.md) · [Project status](docs/aufgaben.md)
- [Employers](docs/arbeitgeber.md) · [Pinpoint](docs/boards.md) · [Feeds](docs/feeds.md) · [Adzuna](docs/adzuna.md) · [Browser portals](docs/portale.md)
- [Source checks](docs/quellenpruefung.md) · [Document checks](docs/dokumentenpruefung.md) · [Job alerts](docs/jobalarmpruefung.md) · [Job titles](docs/berufspruefung.md) · [Linux with Orca](docs/screenreaderpruefung.md)
- [Form tests](docs/formularpruefung.md) · [Local acceptance](docs/lokale-abnahme.md) · [Browser assistant and limits](docs/rust-browser.md) · [Feature verification](docs/rust-abnahme.md)
- [Requirements and market comparison](docs/anforderungsabgleich.md) · [From setup to report](docs/weiterentwicklung.md) · [172 acceptance criteria](docs/abnahme-kriterien.md)

The former Python web and Qt apps last appeared in commit `0267f08`. Their [archived documentation](docs/archiv/), [UI audit](docs/audit-ui.md) and [standalone audit](docs/audit-standalone.md) cover that older code. Settings supports partial imports from the previous database.

</details>

## License

Copyright (C) 2026 justStellaxo

JobFINDER is free software under the [GNU Affero General Public License](LICENSE), version 3 or later (`AGPL-3.0-or-later`), **without warranty**. If you distribute a modified version or offer it over a network, you must make its source available. SearXNG and Rust dependencies retain their respective licenses.

The 0.1.x packages have [additional Hack and Emoji Icon Font licenses](docs/schriftlizenzen-0.1.txt). New packages include them in `licenses/rust-crates.txt`. The location data in `native/data/places.zip` is an abridged version of [GeoNames](https://www.geonames.org) data, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
