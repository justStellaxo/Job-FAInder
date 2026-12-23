# Current scope

The supported local entry point is `python -m jobfinder_api` and `/app`.
See [setup](setup.md) and the [prioritized restructuring plan](restrukturierungsplan.md).
Earlier product, evaluation and alpha plans are historical design material.

| Workflow | Current support |
| --- | --- |
| Search | Profiles, selectable demo and configured live sources, deduplication, ranking, run history and review notes |
| Research | Job details, company context, evidence links and location claims; optional external search APIs |
| Resume | TXT, Markdown, DOCX, PDF, optional OCR, extracted facts, active resume and requirement matching |
| Editing | Suggested changes with fact references, review, editable draft sections, Markdown and text export |
| AI | Configurable Responses API, optional local rules, process-wide session settings and live connection test |
| Storage | SQLite locally, PostgreSQL in Compose; resume originals on disk |

The desktop prototype has fewer controls than the web workspace. There is no
multi-user authorization, automatic application submission, distributed queue
or automatic discovery of every employer. Live sources need configuration.
Changing a model does not automatically reparse an existing cached resume.
