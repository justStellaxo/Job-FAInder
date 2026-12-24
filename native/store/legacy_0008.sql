-- Schema and fictitious rows of a workspace of the previous version, revision 0008.
PRAGMA foreign_keys=OFF;
BEGIN TRANSACTION;
CREATE TABLE alembic_version (
	version_num VARCHAR(32) NOT NULL,
	CONSTRAINT alembic_version_pkc PRIMARY KEY (version_num)
);
INSERT INTO "alembic_version" VALUES('0008_application_attempts');
CREATE TABLE application_attempts (
	target VARCHAR(320) NOT NULL,
	profile_id VARCHAR(36) NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (target)
);
INSERT INTO "application_attempts" VALUES('https://job-boards.greenhouse.io/muster/jobs/2','f1bc68e7-14c6-483c-b9ff-555c1a46a656','2026-12-24 19:57:15.877340');
INSERT INTO "application_attempts" VALUES('https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000001/apply','f1bc68e7-14c6-483c-b9ff-555c1a46a656','2026-12-24 19:57:16.329066');
CREATE TABLE companies (
	id VARCHAR(36) NOT NULL,
	name VARCHAR(255) NOT NULL,
	normalized_name VARCHAR(255) NOT NULL,
	website_url TEXT,
	industry VARCHAR(120),
	product_domain VARCHAR(255),
	headquarters VARCHAR(255),
	size_hint VARCHAR(64),
	summary TEXT,
	hiring_relevance_notes TEXT,
	created_at DATETIME NOT NULL,
	updated_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT uq_companies_normalized_name UNIQUE (normalized_name)
);
CREATE TABLE company_locations (
	id VARCHAR(36) NOT NULL,
	company_id VARCHAR(36) NOT NULL,
	location_name VARCHAR(255) NOT NULL,
	location_scope VARCHAR(64) NOT NULL,
	city VARCHAR(120),
	region VARCHAR(120),
	country VARCHAR(120),
	confidence FLOAT NOT NULL,
	evidence_text TEXT,
	source_url TEXT,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_company_locations_company_id FOREIGN KEY(company_id) REFERENCES companies (id) ON DELETE CASCADE,
	CONSTRAINT uq_company_locations_scope UNIQUE (company_id, location_name, location_scope)
);
CREATE TABLE company_relationships (
	id VARCHAR(36) NOT NULL,
	from_company_id VARCHAR(36) NOT NULL,
	to_company_id VARCHAR(36) NOT NULL,
	relationship_type VARCHAR(32) NOT NULL,
	confidence FLOAT NOT NULL,
	source_url TEXT,
	evidence_text TEXT,
	last_verified_at DATETIME,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_company_relationships_from_company_id FOREIGN KEY(from_company_id) REFERENCES companies (id) ON DELETE CASCADE,
	CONSTRAINT fk_company_relationships_to_company_id FOREIGN KEY(to_company_id) REFERENCES companies (id) ON DELETE CASCADE
);
CREATE TABLE evidence_claims (
	id VARCHAR(36) NOT NULL,
	company_id VARCHAR(36),
	company_location_id VARCHAR(36),
	search_run_result_id VARCHAR(36),
	web_evidence_id VARCHAR(36),
	claim_type VARCHAR(64) NOT NULL,
	claim_subject VARCHAR(255) NOT NULL,
	claim_text TEXT NOT NULL,
	location_scope VARCHAR(64),
	confidence FLOAT NOT NULL,
	verification_status VARCHAR(32) NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_evidence_claims_company_id FOREIGN KEY(company_id) REFERENCES companies (id) ON DELETE CASCADE,
	CONSTRAINT fk_evidence_claims_company_location_id FOREIGN KEY(company_location_id) REFERENCES company_locations (id) ON DELETE SET NULL,
	CONSTRAINT fk_evidence_claims_search_run_result_id FOREIGN KEY(search_run_result_id) REFERENCES search_run_results (id) ON DELETE CASCADE,
	CONSTRAINT fk_evidence_claims_web_evidence_id FOREIGN KEY(web_evidence_id) REFERENCES web_evidence (id) ON DELETE SET NULL
);
CREATE TABLE job_boards (
	name VARCHAR(64) NOT NULL,
	last_success DATETIME NOT NULL,
	count INTEGER NOT NULL,
	PRIMARY KEY (name)
);
INSERT INTO "job_boards" VALUES('greenhouse:muster','2026-12-24 19:57:16.620508',3);
INSERT INTO "job_boards" VALUES('lever:bei-spiel','2026-12-24 19:57:17.672321',2);
INSERT INTO "job_boards" VALUES('arbeitnow:latest','2026-12-24 20:57:17.653301',100);
INSERT INTO "job_boards" VALUES('unbekannt:firma','2026-12-24 20:57:17.653301',1);
CREATE TABLE profile_resumes (
	id VARCHAR(36) NOT NULL,
	search_profile_id VARCHAR(36) NOT NULL,
	resume_id VARCHAR(36) NOT NULL,
	is_active BOOLEAN NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_profile_resumes_search_profile_id FOREIGN KEY(search_profile_id) REFERENCES search_profiles (id) ON DELETE CASCADE,
	CONSTRAINT fk_profile_resumes_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE CASCADE,
	CONSTRAINT uq_profile_resumes_profile_resume UNIQUE (search_profile_id, resume_id)
);
INSERT INTO "profile_resumes" VALUES('69a2c830-9a63-450c-af27-85a5070ffc33','f1bc68e7-14c6-483c-b9ff-555c1a46a656','3bd3d163-61c7-47cd-b77a-8e8120d9c3b4',0,'2026-12-24 19:57:14.276963');
INSERT INTO "profile_resumes" VALUES('d2f20f25-fbe7-4da3-8d52-a8468c6a5c4a','f1bc68e7-14c6-483c-b9ff-555c1a46a656','0780d660-0274-4f2d-a109-a6c2696a3f68',0,'2026-12-24 19:57:14.382848');
CREATE TABLE resume_draft_sections (
	id VARCHAR(36) NOT NULL,
	resume_draft_id VARCHAR(36) NOT NULL,
	section_name VARCHAR(120) NOT NULL,
	section_text TEXT NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_draft_sections_resume_draft_id FOREIGN KEY(resume_draft_id) REFERENCES resume_drafts (id) ON DELETE CASCADE
);
CREATE TABLE resume_drafts (
	id VARCHAR(36) NOT NULL,
	enhancement_run_id VARCHAR(36) NOT NULL,
	status VARCHAR(32) NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_drafts_enhancement_run_id FOREIGN KEY(enhancement_run_id) REFERENCES resume_enhancement_runs (id) ON DELETE CASCADE
);
INSERT INTO "resume_drafts" VALUES('d987dcdc-183a-4165-8058-cb3e1fe94d09','9d8e7c37-8702-4557-8676-2100de9e62bf','created','2026-12-24 19:57:15.219575');
INSERT INTO "resume_drafts" VALUES('b8535fd6-e1a0-4185-8b87-488d4b60e73a','b38165ea-7786-41ca-89e5-57bdce5bd31a','created','2026-12-24 19:57:15.420952');
INSERT INTO "resume_drafts" VALUES('3e94d542-5774-4088-b084-57f7deb8fe0e','5ad4d6b5-263d-4133-be4d-fbf9d36d6bc8','created','2026-12-24 19:57:15.747951');
INSERT INTO "resume_drafts" VALUES('a6456c87-08fc-4953-bf66-02332cea2420','9d3eaf1f-c031-4bb4-a586-11ea19d11de6','created','2026-12-24 19:57:16.056906');
CREATE TABLE resume_enhancement_runs (
	id VARCHAR(36) NOT NULL,
	search_run_result_id VARCHAR(36) NOT NULL,
	resume_id VARCHAR(36),
	status VARCHAR(32) NOT NULL,
	summary TEXT,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_enhancement_runs_search_run_result_id FOREIGN KEY(search_run_result_id) REFERENCES search_run_results (id) ON DELETE CASCADE,
	CONSTRAINT fk_resume_enhancement_runs_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE SET NULL
);
INSERT INTO "resume_enhancement_runs" VALUES('9d8e7c37-8702-4557-8676-2100de9e62bf','eba46c08-9293-4b63-8428-b40184ea51cf','0780d660-0274-4f2d-a109-a6c2696a3f68','completed','Local match: Medium fit. Matched skills: python. Missing skills: sql. Title matches target role.','2026-12-24 19:57:15.165499');
INSERT INTO "resume_enhancement_runs" VALUES('b38165ea-7786-41ca-89e5-57bdce5bd31a','eba46c08-9293-4b63-8428-b40184ea51cf','0780d660-0274-4f2d-a109-a6c2696a3f68','completed','Local match: Medium fit. Matched skills: python. Missing skills: sql. Title matches target role.','2026-12-24 19:57:15.268817');
INSERT INTO "resume_enhancement_runs" VALUES('5ad4d6b5-263d-4133-be4d-fbf9d36d6bc8','eba46c08-9293-4b63-8428-b40184ea51cf','0780d660-0274-4f2d-a109-a6c2696a3f68','completed','Local match: Medium fit. Matched skills: python. Missing skills: sql. Title matches target role.','2026-12-24 19:57:15.626449');
INSERT INTO "resume_enhancement_runs" VALUES('9d3eaf1f-c031-4bb4-a586-11ea19d11de6','3a56887f-a639-4cd0-9be8-64159617a26f','0780d660-0274-4f2d-a109-a6c2696a3f68','completed','Local match: Medium fit. Matched skills: python, sql. Missing skills: none. Remote mode ''hybrid'' fits preferences.','2026-12-24 19:57:15.950017');
CREATE TABLE resume_enhancement_suggestions (
	id VARCHAR(36) NOT NULL,
	enhancement_run_id VARCHAR(36) NOT NULL,
	resume_fact_id VARCHAR(36),
	requirement_text TEXT NOT NULL,
	original_resume_text TEXT,
	suggested_text TEXT NOT NULL,
	reason TEXT NOT NULL,
	confidence FLOAT NOT NULL,
	truthfulness_status VARCHAR(32) NOT NULL,
	user_decision VARCHAR(32) NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_enhancement_suggestions_enhancement_run_id FOREIGN KEY(enhancement_run_id) REFERENCES resume_enhancement_runs (id) ON DELETE CASCADE,
	CONSTRAINT fk_resume_enhancement_suggestions_resume_fact_id FOREIGN KEY(resume_fact_id) REFERENCES resume_facts (id) ON DELETE SET NULL
);
CREATE TABLE resume_facts (
	id VARCHAR(36) NOT NULL,
	resume_id VARCHAR(36) NOT NULL,
	resume_parse_id VARCHAR(36),
	fact_type VARCHAR(64) NOT NULL,
	fact_value TEXT NOT NULL,
	normalized_value VARCHAR(255) NOT NULL,
	source_text TEXT,
	source_start INTEGER,
	source_end INTEGER,
	confidence FLOAT NOT NULL,
	user_confirmed BOOLEAN NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_facts_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE CASCADE,
	CONSTRAINT fk_resume_facts_resume_parse_id FOREIGN KEY(resume_parse_id) REFERENCES resume_parses (id) ON DELETE SET NULL
);
INSERT INTO "resume_facts" VALUES('2be24c11-8cc3-4931-b4a5-74e99bd97c83','0780d660-0274-4f2d-a109-a6c2696a3f68','9e3dbea8-f05e-4dd1-8b16-93a63aabe2c6','skill','Python','python','Python',12,18,0.95,1,'2026-12-24 19:57:13.513602');
INSERT INTO "resume_facts" VALUES('0de6dcf9-bd47-4746-bfc6-8e320be6edd5','0780d660-0274-4f2d-a109-a6c2696a3f68','9e3dbea8-f05e-4dd1-8b16-93a63aabe2c6','skill','Docker','docker','Docker',27,33,0.95,0,'2026-12-24 19:57:13.513602');
INSERT INTO "resume_facts" VALUES('c3e43086-c737-4d97-9f1c-05670171fdc9','0780d660-0274-4f2d-a109-a6c2696a3f68','9e3dbea8-f05e-4dd1-8b16-93a63aabe2c6','skill','SQL','sql','SQL',23,26,0.95,1,'2026-12-24 19:57:13.513602');
INSERT INTO "resume_facts" VALUES('2b477cc4-05f9-4938-9285-98f31e5ab139','3bd3d163-61c7-47cd-b77a-8e8120d9c3b4','a2f7caab-d056-4c2c-a50f-8f520922937b','skill','Python','python','Python',32,38,0.95,1,'2026-12-24 19:57:13.639835');
CREATE TABLE resume_matches (
	id VARCHAR(36) NOT NULL,
	search_run_result_id VARCHAR(36) NOT NULL,
	resume_id VARCHAR(36),
	resume_match_score FLOAT NOT NULL,
	summary TEXT,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_matches_search_run_result_id FOREIGN KEY(search_run_result_id) REFERENCES search_run_results (id) ON DELETE CASCADE,
	CONSTRAINT fk_resume_matches_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE SET NULL
);
CREATE TABLE resume_parses (
	id VARCHAR(36) NOT NULL,
	resume_id VARCHAR(36) NOT NULL,
	parser_version VARCHAR(64) NOT NULL,
	raw_text TEXT NOT NULL,
	structured_json JSON,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_parses_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE CASCADE
);
CREATE TABLE resume_requirement_matches (
	id VARCHAR(36) NOT NULL,
	resume_match_id VARCHAR(36) NOT NULL,
	resume_fact_id VARCHAR(36),
	requirement_type VARCHAR(64) NOT NULL,
	requirement_text TEXT NOT NULL,
	match_status VARCHAR(32) NOT NULL,
	evidence_text TEXT,
	confidence FLOAT NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_requirement_matches_resume_match_id FOREIGN KEY(resume_match_id) REFERENCES resume_matches (id) ON DELETE CASCADE,
	CONSTRAINT fk_resume_requirement_matches_resume_fact_id FOREIGN KEY(resume_fact_id) REFERENCES resume_facts (id) ON DELETE SET NULL
);
CREATE TABLE resume_versions (
	id VARCHAR(36) NOT NULL,
	resume_id VARCHAR(36) NOT NULL,
	version_label VARCHAR(120) NOT NULL,
	storage_path TEXT NOT NULL,
	checksum_sha256 VARCHAR(64) NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_resume_versions_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE CASCADE
);
INSERT INTO "resume_versions" VALUES('4377f1fb-afa5-4ee7-af1f-ece7e5a0d9d2','0780d660-0274-4f2d-a109-a6c2696a3f68','original','C:\Beispiel\resumes\0e6697149c43e017_Lebenslauf_M_rz.txt','0e6697149c43e01784373a10949ef08d33fd6fb470a782bc51c244443ae95cd3','2026-12-24 19:57:13.209340');
INSERT INTO "resume_versions" VALUES('b6b4a695-de45-46b3-ad01-3c9d3cd91775','3bd3d163-61c7-47cd-b77a-8e8120d9c3b4','original','C:\Beispiel\resumes\3ad9a6c9b9504a24_alt.txt','3ad9a6c9b9504a24518a9f0680307c4bf01c6a35bc38a8f929db85d491055aaf','2026-12-24 19:57:13.571201');
INSERT INTO "resume_versions" VALUES('c691cf72-3541-4b44-b5e1-8b95440db89a','9d8f497a-fa08-4ce6-8efd-9670002d3c57','original','C:\Beispiel\resumes\a946538ab3869d21_ohne-profil.txt','a946538ab3869d21bfa421b11203140e54283b1cae98701bb1b933ec1fa8d5bb','2026-12-24 19:57:13.673438');
INSERT INTO "resume_versions" VALUES('44508966-bd93-45c5-beba-ef0bd392e60f','762ad118-4b79-4c22-91c3-6a92180e69c6','original','C:\Beispiel\resumes\1d1ea4b5598bebdc_scan.txt','1d1ea4b5598bebdc228a9166079766ea619305b76f41c324988f0f410dac1b14','2026-12-24 19:57:13.884242');
CREATE TABLE resumes (
	id VARCHAR(36) NOT NULL,
	original_filename VARCHAR(255) NOT NULL,
	content_type VARCHAR(120) NOT NULL,
	storage_path TEXT NOT NULL,
	checksum_sha256 VARCHAR(64) NOT NULL,
	size_bytes INTEGER NOT NULL,
	raw_text TEXT,
	created_at DATETIME NOT NULL,
	updated_at DATETIME NOT NULL,
	PRIMARY KEY (id)
);
INSERT INTO "resumes" VALUES('0780d660-0274-4f2d-a109-a6c2696a3f68','Lebenslauf März.txt','text/plain','C:\Beispiel\resumes\0e6697149c43e017_Lebenslauf_M_rz.txt','0e6697149c43e01784373a10949ef08d33fd6fb470a782bc51c244443ae95cd3',39,'Test Person
Python und SQL
Docker
Köln','2026-12-24 19:57:13.206343','2026-12-24 19:57:13.509601');
INSERT INTO "resumes" VALUES('3bd3d163-61c7-47cd-b77a-8e8120d9c3b4','alt.txt','text/plain','C:\Beispiel\resumes\3ad9a6c9b9504a24_alt.txt','3ad9a6c9b9504a24518a9f0680307c4bf01c6a35bc38a8f929db85d491055aaf',39,'Test Person
Frühere Fassung mit Python','2026-12-24 19:57:13.569202','2026-12-24 19:57:13.636840');
INSERT INTO "resumes" VALUES('9d8f497a-fa08-4ce6-8efd-9670002d3c57','ohne-profil.txt','text/plain','C:\Beispiel\resumes\a946538ab3869d21_ohne-profil.txt','a946538ab3869d21bfa421b11203140e54283b1cae98701bb1b933ec1fa8d5bb',33,'Test Person
Pflege und Verwaltung','2026-12-24 19:57:13.671438','2026-12-24 19:57:13.843611');
INSERT INTO "resumes" VALUES('762ad118-4b79-4c22-91c3-6a92180e69c6','scan.txt','text/plain','C:\Beispiel\resumes\1d1ea4b5598bebdc_scan.txt','1d1ea4b5598bebdc228a9166079766ea619305b76f41c324988f0f410dac1b14',19,NULL,'2026-12-24 19:57:13.882921','2026-12-24 19:57:14.005049');
CREATE TABLE "search_profiles" (
	id VARCHAR(36) NOT NULL,
	name VARCHAR(120) NOT NULL,
	target_titles JSON NOT NULL,
	required_skills JSON NOT NULL,
	nice_to_have_skills JSON NOT NULL,
	preferred_locations JSON NOT NULL,
	remote_preferences JSON NOT NULL,
	preferred_languages JSON NOT NULL,
	salary_min INTEGER,
	salary_max INTEGER,
	blacklisted_companies JSON NOT NULL,
	whitelisted_companies JSON NOT NULL,
	created_at DATETIME NOT NULL,
	updated_at DATETIME NOT NULL,
	priority_skills JSON DEFAULT '[]' NOT NULL,
	active_resume_id VARCHAR(36),
	PRIMARY KEY (id),
	CONSTRAINT uq_search_profiles_name UNIQUE (name),
	CONSTRAINT fk_search_profiles_active_resume_id FOREIGN KEY(active_resume_id) REFERENCES resumes (id) ON DELETE SET NULL
);
INSERT INTO "search_profiles" VALUES('f1bc68e7-14c6-483c-b9ff-555c1a46a656','Backend Köln','["Python Developer", "Backend Engineer"]','["python", "sql"]','["rust"]','["Berlin", "K\u00f6ln"]','["remote", "hybrid"]','["de"]',60000,NULL,'["Beispiel, Inc."]','["Muster GmbH"]','2026-12-24 19:57:14.193050','2026-12-24 19:57:14.391373','["python"]','0780d660-0274-4f2d-a109-a6c2696a3f68');
INSERT INTO "search_profiles" VALUES('4ece2410-28e3-4f6b-94a0-3c8c2ad8e47a','Pflege','["Pflegefachkraft"]','[]','[]','["Hamburg"]','[]','[]',NULL,NULL,'[]','[]','2026-12-24 19:57:14.227169','2026-12-24 19:57:14.227169','[]',NULL);
CREATE TABLE search_run_events (
	id VARCHAR(36) NOT NULL,
	search_run_id VARCHAR(36) NOT NULL,
	event_type VARCHAR(64) NOT NULL,
	message TEXT,
	payload_json JSON,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_search_run_events_search_run_id FOREIGN KEY(search_run_id) REFERENCES search_runs (id) ON DELETE CASCADE
);
CREATE TABLE search_run_results (
	id VARCHAR(36) NOT NULL,
	search_run_id VARCHAR(36) NOT NULL,
	source_name VARCHAR(64) NOT NULL,
	external_job_id VARCHAR(255) NOT NULL,
	canonical_url TEXT NOT NULL,
	company_name VARCHAR(255) NOT NULL,
	title VARCHAR(255) NOT NULL,
	location_raw VARCHAR(255) NOT NULL,
	location_normalized VARCHAR(255),
	remote_type VARCHAR(32) NOT NULL,
	description_text TEXT NOT NULL,
	required_skills JSON NOT NULL,
	rules_score FLOAT NOT NULL,
	final_score FLOAT NOT NULL,
	fit_band VARCHAR(16) NOT NULL,
	matching_skills JSON NOT NULL,
	missing_skills JSON NOT NULL,
	reasons JSON NOT NULL,
	created_at DATETIME NOT NULL, llm_model VARCHAR(255), llm_task_type VARCHAR(64), llm_route_name VARCHAR(32), llm_prompt_version VARCHAR(64), llm_latency_ms FLOAT, llm_validation_status VARCHAR(32), llm_raw_response JSON, fit_explanation_summary TEXT, review_status VARCHAR(32) DEFAULT 'unreviewed' NOT NULL, review_notes TEXT, company_id VARCHAR(36), company_summary TEXT, company_domain VARCHAR(255), company_headquarters VARCHAR(255), company_relationship_summary TEXT,
	PRIMARY KEY (id),
	CONSTRAINT fk_search_run_results_search_run_id FOREIGN KEY(search_run_id) REFERENCES search_runs (id) ON DELETE CASCADE
);
INSERT INTO "search_run_results" VALUES('76673eae-8ee3-4c42-b20d-f8221368f631','75e0b6f6-0f23-4630-b05c-f3f51ebba764','greenhouse','muster-1','https://job-boards.greenhouse.io/muster/jobs/1','muster','Python Developer','Berlin','berlin','onsite','Python, SQL und Docker. Homeoffice möglich.','["python", "sql", "docker"]',86.67,86.67,'high','["python", "sql"]','[]','["Title matches target role.", "Location matches preferred region.", "Must-have skill coverage is 100%."]','2026-12-24 19:57:14.623652',NULL,NULL,NULL,NULL,NULL,NULL,'null','High fit. Matched skills: python, sql. Missing skills: none. Title matches target role.','interview','Gespräch; Unterlagen mitbringen',NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('eba46c08-9293-4b63-8428-b40184ea51cf','75e0b6f6-0f23-4630-b05c-f3f51ebba764','greenhouse','muster-2','https://job-boards.greenhouse.io/muster/jobs/2','muster','Backend Engineer','Hamburg','hamburg','unknown','Python; "Rust" & Kubernetes','["python", "kubernetes", "rust"]',58.33,58.33,'medium','["python"]','["sql"]','["Title matches target role.", "Remote mode is unknown, flagged for manual review.", "Must-have skill coverage is 50%.", "Nice-to-have skills are present."]','2026-12-24 19:57:14.623652',NULL,NULL,NULL,NULL,NULL,NULL,'null','Medium fit. Matched skills: python. Missing skills: sql. Title matches target role.','applied',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('f50ac9f3-5f95-425d-aafa-283015e65be2','75e0b6f6-0f23-4630-b05c-f3f51ebba764','greenhouse','muster-3','https://job-boards.greenhouse.io/muster/jobs/3','muster','Projektleitung (m/w/d)','München','münchen','unknown','Vor Ort. Büropflicht.','[]',5.0,5.0,'low','[]','["python", "sql"]','["Remote mode is unknown, flagged for manual review.", "Must-have skill coverage is 0%."]','2026-12-24 19:57:14.623652',NULL,NULL,NULL,NULL,NULL,NULL,'null','Low fit. Matched skills: none. Missing skills: python, sql. Remote mode is unknown, flagged for manual review.','ignored',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('3a56887f-a639-4cd0-9be8-64159617a26f','75e0b6f6-0f23-4630-b05c-f3f51ebba764','lever','bei-spiel-00000000-0000-4000-8000-000000000001','https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000001','bei-spiel','Data Engineer','Köln','köln','hybrid','Python und SQL, hybrid','["python", "sql"]',65.0,65.0,'medium','["python", "sql"]','[]','["Remote mode ''hybrid'' fits preferences.", "Must-have skill coverage is 100%."]','2026-12-24 19:57:14.623652',NULL,NULL,NULL,NULL,NULL,NULL,'null','Medium fit. Matched skills: python, sql. Missing skills: none. Remote mode ''hybrid'' fits preferences.','check_submission',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('e4b3e44e-c16e-4b7e-bf6c-c3280874b299','75e0b6f6-0f23-4630-b05c-f3f51ebba764','lever','bei-spiel-00000000-0000-4000-8000-000000000002','https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000002','bei-spiel','Support','Köln','köln','unknown','Kundendienst','[]',15.0,15.0,'low','[]','["python", "sql"]','["Location matches preferred region.", "Must-have skill coverage is 0%."]','2026-12-24 19:57:14.623652',NULL,NULL,NULL,NULL,NULL,NULL,'null','Low fit. Matched skills: none. Missing skills: python, sql. Location matches preferred region.','rejected','Absage per E-Mail',NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('b54192ad-c7d9-403a-ada5-fe5d473c8864','baf7eaf3-72f2-4fd0-92d6-0158014fd9f6','greenhouse','muster-1','https://job-boards.greenhouse.io/muster/jobs/1','muster','Python Developer','Berlin','berlin','onsite','Python, SQL und Docker. Homeoffice möglich.','["python", "sql", "docker"]',86.67,86.67,'high','["python", "sql"]','[]','["Title matches target role.", "Location matches preferred region.", "Must-have skill coverage is 100%."]','2026-12-24 19:57:16.663045',NULL,NULL,NULL,NULL,NULL,NULL,'null','High fit. Matched skills: python, sql. Missing skills: none. Title matches target role.','interview','Gespräch; Unterlagen mitbringen',NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('d1b62ea7-c43a-44b8-90ce-ca86a9ec6846','baf7eaf3-72f2-4fd0-92d6-0158014fd9f6','greenhouse','muster-2','https://job-boards.greenhouse.io/muster/jobs/2','muster','Backend Engineer','Hamburg','hamburg','unknown','Python; "Rust" & Kubernetes','["python", "kubernetes", "rust"]',58.33,58.33,'medium','["python"]','["sql"]','["Title matches target role.", "Remote mode is unknown, flagged for manual review.", "Must-have skill coverage is 50%.", "Nice-to-have skills are present."]','2026-12-24 19:57:16.663045',NULL,NULL,NULL,NULL,NULL,NULL,'null','Medium fit. Matched skills: python. Missing skills: sql. Title matches target role.','applied',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('a5e46240-8f6c-4e94-89af-780482f29151','baf7eaf3-72f2-4fd0-92d6-0158014fd9f6','greenhouse','muster-3','https://job-boards.greenhouse.io/muster/jobs/3','muster','Projektleitung (m/w/d)','München','münchen','unknown','Vor Ort. Büropflicht.','[]',5.0,5.0,'low','[]','["python", "sql"]','["Remote mode is unknown, flagged for manual review.", "Must-have skill coverage is 0%."]','2026-12-24 19:57:16.663045',NULL,NULL,NULL,NULL,NULL,NULL,'null','Low fit. Matched skills: none. Missing skills: python, sql. Remote mode is unknown, flagged for manual review.','ignored',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('c00fea0b-44b2-49dd-8a48-446db524d763','4372cbbf-4f29-4dae-9fb3-7cb8cbc3071a','lever','bei-spiel-00000000-0000-4000-8000-000000000001','https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000001','bei-spiel','Data Engineer','Köln','köln','hybrid','Python und SQL, hybrid','["python", "sql"]',0.0,0.0,'low','[]','[]','[]','2026-12-24 19:57:17.700743',NULL,NULL,NULL,NULL,NULL,NULL,'null','Low fit. Matched skills: none. Missing skills: none. Manual review required.','unreviewed',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('510a91dd-8ad0-43bb-a7ce-d709305bedcb','4372cbbf-4f29-4dae-9fb3-7cb8cbc3071a','lever','bei-spiel-00000000-0000-4000-8000-000000000002','https://jobs.lever.co/bei-spiel/00000000-0000-4000-8000-000000000002','bei-spiel','Support','Köln','köln','unknown','Kundendienst','[]',5.0,5.0,'low','[]','[]','["Remote mode is unknown, flagged for manual review."]','2026-12-24 19:57:17.700743',NULL,NULL,NULL,NULL,NULL,NULL,'null','Low fit. Matched skills: none. Missing skills: none. Remote mode is unknown, flagged for manual review.','unreviewed',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('20000000-0000-4000-8000-000000000001','10000000-0000-4000-8000-000000000001','web-search','brave-abc','https://job-boards.greenhouse.io/muster/jobs/1?utm_source=web','LinkedIn result','Python Developer','Berlin','berlin','onsite','Kurzer Auszug','["python", "sql", "docker"]',86.67,86.67,'high','["python", "sql"]','[]','["Title matches target role.", "Location matches preferred region.", "Must-have skill coverage is 100%."]','2026-12-24 20:57:17.653301',NULL,NULL,NULL,NULL,NULL,NULL,'null','High fit. Matched skills: python, sql. Missing skills: none. Title matches target role.','unreviewed',NULL,NULL,NULL,NULL,NULL,NULL);
INSERT INTO "search_run_results" VALUES('20000000-0000-4000-8000-000000000002','missing','greenhouse','muster-1','https://job-boards.greenhouse.io/muster/jobs/1','muster','Python Developer','Berlin','berlin','onsite','Python, SQL und Docker. Homeoffice möglich.','["python", "sql", "docker"]',86.67,86.67,'high','["python", "sql"]','[]','["Title matches target role.", "Location matches preferred region.", "Must-have skill coverage is 100%."]','2026-12-24 19:57:14.623652',NULL,NULL,NULL,NULL,NULL,NULL,'null','High fit. Matched skills: python, sql. Missing skills: none. Title matches target role.','unreviewed',NULL,NULL,NULL,NULL,NULL,NULL);
CREATE TABLE search_run_sources (
	id VARCHAR(36) NOT NULL,
	search_run_id VARCHAR(36) NOT NULL,
	source_name VARCHAR(64) NOT NULL,
	status VARCHAR(32) NOT NULL,
	fetched_count INTEGER DEFAULT '0' NOT NULL,
	error_message TEXT,
	PRIMARY KEY (id),
	CONSTRAINT fk_search_run_sources_search_run_id FOREIGN KEY(search_run_id) REFERENCES search_runs (id) ON DELETE CASCADE
);
INSERT INTO "search_run_sources" VALUES('59a65e86-8d40-4e48-96d8-dddbbfe86966','75e0b6f6-0f23-4630-b05c-f3f51ebba764','greenhouse:muster','completed',3,NULL);
INSERT INTO "search_run_sources" VALUES('f52e502d-dab0-42e7-91f7-483beb1f7e44','75e0b6f6-0f23-4630-b05c-f3f51ebba764','lever:bei-spiel','completed',2,NULL);
INSERT INTO "search_run_sources" VALUES('a435e742-a968-482a-9bd8-1962c97b09b4','baf7eaf3-72f2-4fd0-92d6-0158014fd9f6','greenhouse:muster','completed',3,NULL);
INSERT INTO "search_run_sources" VALUES('81ca10c4-a659-4f1e-b73a-380e008ced62','baf7eaf3-72f2-4fd0-92d6-0158014fd9f6','lever:bei-spiel','failed',0,'Source unavailable. Check board configuration and retry.');
INSERT INTO "search_run_sources" VALUES('aa75a0cb-7d81-44dd-a4dd-6ff2562312c9','25fc54a0-c771-4e14-9f9c-b1d7cda93548','greenhouse:muster','failed',0,'Source unavailable. Check board configuration and retry.');
INSERT INTO "search_run_sources" VALUES('a0846bf1-d153-4d9c-9c72-3240cb6fc74c','4372cbbf-4f29-4dae-9fb3-7cb8cbc3071a','lever:bei-spiel','completed',2,NULL);
CREATE TABLE "search_runs" (
	id VARCHAR(36) NOT NULL,
	search_profile_id VARCHAR(36) NOT NULL,
	status VARCHAR(32) NOT NULL,
	started_at DATETIME NOT NULL,
	completed_at DATETIME,
	error_message TEXT,
	summary_json JSON,
	resume_id VARCHAR(36),
	PRIMARY KEY (id),
	CONSTRAINT fk_search_runs_search_profile_id FOREIGN KEY(search_profile_id) REFERENCES search_profiles (id) ON DELETE CASCADE,
	CONSTRAINT fk_search_runs_resume_id FOREIGN KEY(resume_id) REFERENCES resumes (id) ON DELETE SET NULL
);
INSERT INTO "search_runs" VALUES('75e0b6f6-0f23-4630-b05c-f3f51ebba764','f1bc68e7-14c6-483c-b9ff-555c1a46a656','completed','2026-12-24 19:57:14.544549','2026-12-24 19:57:14.666871',NULL,'{"run_id": "75e0b6f6-0f23-4630-b05c-f3f51ebba764", "status": "completed", "input_jobs": 5, "unique_jobs": 5, "excluded_jobs": 0, "duplicate_groups": 0, "persisted_results": 5, "scored_jobs": [{"job_id": "muster-1", "score": 86.67, "fit_band": "high"}, {"job_id": "muster-2", "score": 58.33, "fit_band": "medium"}, {"job_id": "muster-3", "score": 5.0, "fit_band": "low"}, {"job_id": "bei-spiel-00000000-0000-4000-8000-000000000001", "score": 65.0, "fit_band": "medium"}, {"job_id": "bei-spiel-00000000-0000-4000-8000-000000000002", "score": 15.0, "fit_band": "low"}], "llm_enabled": false, "llm_enriched_jobs": 0, "llm_failed_jobs": 0, "fit_band_counts": {"high": 1, "medium": 2, "low": 2}, "review_status_counts": {"unreviewed": 5}}','0780d660-0274-4f2d-a109-a6c2696a3f68');
INSERT INTO "search_runs" VALUES('baf7eaf3-72f2-4fd0-92d6-0158014fd9f6','f1bc68e7-14c6-483c-b9ff-555c1a46a656','partial','2026-12-24 19:57:16.592043','2026-12-24 19:57:16.684569',NULL,'{"run_id": "baf7eaf3-72f2-4fd0-92d6-0158014fd9f6", "status": "partial", "input_jobs": 3, "unique_jobs": 3, "excluded_jobs": 0, "duplicate_groups": 0, "persisted_results": 3, "scored_jobs": [{"job_id": "muster-1", "score": 86.67, "fit_band": "high"}, {"job_id": "muster-2", "score": 58.33, "fit_band": "medium"}, {"job_id": "muster-3", "score": 5.0, "fit_band": "low"}], "llm_enabled": false, "llm_enriched_jobs": 0, "llm_failed_jobs": 0, "fit_band_counts": {"high": 1, "medium": 1, "low": 1}, "review_status_counts": {"interview": 1, "applied": 1, "ignored": 1}}','0780d660-0274-4f2d-a109-a6c2696a3f68');
INSERT INTO "search_runs" VALUES('25fc54a0-c771-4e14-9f9c-b1d7cda93548','f1bc68e7-14c6-483c-b9ff-555c1a46a656','failed','2026-12-24 19:57:17.180472','2026-12-24 19:57:17.207013','All sources failed.',NULL,'0780d660-0274-4f2d-a109-a6c2696a3f68');
INSERT INTO "search_runs" VALUES('4372cbbf-4f29-4dae-9fb3-7cb8cbc3071a','4ece2410-28e3-4f6b-94a0-3c8c2ad8e47a','completed','2026-12-24 19:57:17.653301','2026-12-24 19:57:17.721941',NULL,'{"run_id": "4372cbbf-4f29-4dae-9fb3-7cb8cbc3071a", "status": "completed", "input_jobs": 2, "unique_jobs": 2, "excluded_jobs": 0, "duplicate_groups": 0, "persisted_results": 2, "scored_jobs": [{"job_id": "bei-spiel-00000000-0000-4000-8000-000000000001", "score": 0.0, "fit_band": "low"}, {"job_id": "bei-spiel-00000000-0000-4000-8000-000000000002", "score": 5.0, "fit_band": "low"}], "llm_enabled": false, "llm_enriched_jobs": 0, "llm_failed_jobs": 0, "fit_band_counts": {"low": 2}, "review_status_counts": {"unreviewed": 2}}',NULL);
INSERT INTO "search_runs" VALUES('10000000-0000-4000-8000-000000000001','f1bc68e7-14c6-483c-b9ff-555c1a46a656','cancelled','2026-12-24 20:57:17.653301','2026-12-24 20:57:17.653301',NULL,NULL,NULL);
CREATE TABLE web_evidence (
	id VARCHAR(36) NOT NULL,
	company_id VARCHAR(36),
	search_run_result_id VARCHAR(36),
	evidence_kind VARCHAR(32) NOT NULL,
	source_url TEXT NOT NULL,
	title VARCHAR(255),
	snippet TEXT NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	CONSTRAINT fk_web_evidence_company_id FOREIGN KEY(company_id) REFERENCES companies (id) ON DELETE CASCADE,
	CONSTRAINT fk_web_evidence_search_run_result_id FOREIGN KEY(search_run_result_id) REFERENCES search_run_results (id) ON DELETE CASCADE
);
CREATE INDEX ix_search_run_sources_search_run_id ON search_run_sources (search_run_id);
CREATE INDEX ix_search_run_results_search_run_id ON search_run_results (search_run_id);
CREATE INDEX ix_search_run_events_search_run_id ON search_run_events (search_run_id);
CREATE INDEX ix_companies_normalized_name ON companies (normalized_name);
CREATE INDEX ix_company_relationships_from_company_id ON company_relationships (from_company_id);
CREATE INDEX ix_company_relationships_to_company_id ON company_relationships (to_company_id);
CREATE INDEX ix_search_run_results_company_id ON search_run_results (company_id);
CREATE INDEX ix_web_evidence_company_id ON web_evidence (company_id);
CREATE INDEX ix_web_evidence_search_run_result_id ON web_evidence (search_run_result_id);
CREATE INDEX ix_resumes_checksum_sha256 ON resumes (checksum_sha256);
CREATE INDEX ix_search_profiles_name ON search_profiles (name);
CREATE INDEX ix_search_profiles_active_resume_id ON search_profiles (active_resume_id);
CREATE INDEX ix_search_runs_search_profile_id ON search_runs (search_profile_id);
CREATE INDEX ix_search_runs_resume_id ON search_runs (resume_id);
CREATE INDEX ix_profile_resumes_search_profile_id ON profile_resumes (search_profile_id);
CREATE INDEX ix_profile_resumes_resume_id ON profile_resumes (resume_id);
CREATE INDEX ix_resume_versions_resume_id ON resume_versions (resume_id);
CREATE INDEX ix_resume_parses_resume_id ON resume_parses (resume_id);
CREATE INDEX ix_resume_facts_resume_id ON resume_facts (resume_id);
CREATE INDEX ix_resume_facts_resume_parse_id ON resume_facts (resume_parse_id);
CREATE INDEX ix_resume_facts_normalized_value ON resume_facts (normalized_value);
CREATE INDEX ix_company_locations_company_id ON company_locations (company_id);
CREATE INDEX ix_evidence_claims_company_id ON evidence_claims (company_id);
CREATE INDEX ix_evidence_claims_company_location_id ON evidence_claims (company_location_id);
CREATE INDEX ix_evidence_claims_search_run_result_id ON evidence_claims (search_run_result_id);
CREATE INDEX ix_evidence_claims_web_evidence_id ON evidence_claims (web_evidence_id);
CREATE UNIQUE INDEX ix_resume_matches_search_run_result_id ON resume_matches (search_run_result_id);
CREATE INDEX ix_resume_matches_resume_id ON resume_matches (resume_id);
CREATE INDEX ix_resume_requirement_matches_resume_match_id ON resume_requirement_matches (resume_match_id);
CREATE INDEX ix_resume_requirement_matches_resume_fact_id ON resume_requirement_matches (resume_fact_id);
CREATE INDEX ix_resume_enhancement_runs_search_run_result_id ON resume_enhancement_runs (search_run_result_id);
CREATE INDEX ix_resume_enhancement_runs_resume_id ON resume_enhancement_runs (resume_id);
CREATE INDEX ix_resume_enhancement_suggestions_enhancement_run_id ON resume_enhancement_suggestions (enhancement_run_id);
CREATE INDEX ix_resume_enhancement_suggestions_resume_fact_id ON resume_enhancement_suggestions (resume_fact_id);
CREATE INDEX ix_resume_drafts_enhancement_run_id ON resume_drafts (enhancement_run_id);
CREATE INDEX ix_resume_draft_sections_resume_draft_id ON resume_draft_sections (resume_draft_id);
CREATE INDEX ix_posting_identity ON search_run_results (source_name, external_job_id);
COMMIT;
