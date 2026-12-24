# Current scope

The supported local entry point is `python -m jobfinder_api` and `/app`.
See [setup](setup.md) and the [prioritized restructuring plan](restrukturierungsplan.md).
Earlier product, evaluation and alpha plans are historical design material.

| Workflow | Current support |
| --- | --- |
| Search | Profiles, selectable demo and configured live sources, deduplication, ranking, run history and review notes |
| Research | Job details, company context, evidence links and location claims; optional external search APIs |
| Resume | TXT, Markdown, DOCX, PDF, optional OCR, extracted facts, active resume and requirement matching |
| Editing | Fact review, supported suggestions, editable drafts, Word CV and Markdown/text planning export |
| AI | Configurable Responses API, optional local rules, process-wide session settings and live connection test |
| Storage | SQLite locally, PostgreSQL in Compose; resume originals on disk |
| Sources | 8 employer platforms, 6 public feeds, 28 external portals |
| Applications | Match cards, review, manual export and assisted submission on compatible hosted Greenhouse, Lever and Ashby forms |

The optional Qt desktop window runs the same dashboard. There is no
multi-user authorization, unattended mass submission, distributed queue
or automatic discovery of every employer. Configure employers via **Live boards**.
Changing a model does not reanalyse existing resumes until requested. **Analyse again**
adds newly extracted facts and keeps existing edits. Review your exported Word
document before applying: it uses extracted text, without the original file's layout.
