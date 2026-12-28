"""Replay fictional answers with the local Glimmer tokenizer and XGrammar, without weights."""

import json
import os
import sys
import tempfile
from importlib.metadata import version
from pathlib import Path

import inference
import prepare
import review
import service
from review import require

FILES = (
    "config.json",
    "generation_config.json",
    "tokenizer.json",
    "tokenizer_config.json",
    "chat_template.jinja",
)
STRING = {"type": "string"}


def closed(**fields):
    return {
        "type": "object",
        "properties": fields,
        "required": list(fields),
        "additionalProperties": False,
    }


def job_example(body):
    """Only allow the three expected contracts. Keep the actual Rust field order."""
    spec = body["response_format"]["json_schema"]
    require(len(body["messages"]) == 2 and body["max_tokens"] == 4096)
    data = service._parse(body["messages"][-1]["content"], ValueError())
    require(isinstance(data, dict) and data.keys() == {"job", "cv"})
    require(isinstance(data["job"], str) and (data["cv"] is None or isinstance(data["cv"], str)))
    if spec["name"] == "tailored_cv":
        require(data["cv"])
        item = closed(cv_quote=STRING, job_quote=STRING, rewrite=STRING)
        require(spec["schema"] == closed(edits={"type": "array", "items": item}))
        edit = {
            "cv_quote": "Briefe sortiert",
            "job_quote": "Sortieren",
            "rewrite": "Briefe geordnet",
        }
        return "edits", {"edits": [edit]}

    require(spec["name"] == "job_hints")
    cv = data["cv"] is not None
    categories = ["company", "task", "requirement", "question"]
    if cv:
        categories.extend(["match", "gap"])
    item = closed(
        category=STRING | {"enum": categories},
        statement=STRING,
        job_quote=STRING,
        cv_quote={"type": ["string", "null"]},
    )
    require(spec["schema"] == closed(hints={"type": "array", "items": item}))
    # XGrammar uses the order in properties, which can differ from required.
    hint = {
        "category": "match" if cv else "company",
        "cv_quote": "Briefe sortiert" if cv else None,
        "job_quote": "Wir sortieren Briefe.",
        "statement": "Briefe sortiert." if cv else "Die Firma sortiert Briefe.",
    }
    return hint["category"], {"hints": [hint]}


def extra_examples():
    yield "probe", closed(ok={"type": "boolean"}), {"ok": True}, 64
    yield (
        "detail",
        closed(picture={"type": "integer"}, visible={"type": ["boolean", "null"]}),
        {"picture": 501, "visible": None},
        4096,
    )
    speech = closed(
        spoken_text=STRING | {"minLength": 1},
        delivery_labels={"type": "array", "items": STRING},
        changes={"type": "array", "items": closed(before=STRING, after=STRING, reason=STRING)},
        confidence={"type": "number", "minimum": 0.0, "maximum": 1.0},
        evidence={"type": "array", "minItems": 1, "items": STRING},
    )
    answer = {
        "spoken_text": "Rot und Blau.",
        "delivery_labels": [],
        "changes": [{"before": "blau", "after": "Blau", "reason": "Farbname"}],
        "confidence": 0.85,
        "evidence": ["Zwei Farben"],
    }
    yield "speech_revision_proposal", speech, answer, 512
    # Fictional casting metadata only. The partner retains final review.
    casting = {
        "age_band": "adult",
        "pitch": "low",
        "texture": "clear",
        "pace": "measured",
        "energy": "medium",
        "accent_family": "neutral",
        "role": "narrator",
    }
    text = STRING | {"minLength": 1}
    yield (
        "casting_brief",
        closed(
            **dict.fromkeys(casting, text),
            confidence={"type": "number", "minimum": 0.0, "maximum": 1.0},
            evidence={"type": "array", "minItems": 1, "items": text},
        ),
        casting | {"confidence": 0.85, "evidence": ["Erwachsene Erzählerstimme, ruhiges Tempo."]},
        512,
    )


def cases(raw):
    request = review.request_data(raw)
    examples = []
    schemas = {}
    for body in request["input"]:
        key, answer = job_example(body)
        schema = service._encode(body["response_format"]["json_schema"]["schema"])
        require(schemas.setdefault(key, schema) == schema)
        examples.append((body, answer))
    require(schemas.keys() == {"company", "match", "edits"})
    for name, schema, answer, budget in extra_examples():
        body = {
            "model": service.MODEL,
            "stream": False,
            "n": 1,
            "temperature": 0,
            "max_tokens": budget,
            "messages": [
                {"role": "system", "content": "Antworte nur im vorgegebenen Format."},
                {
                    "role": "user",
                    "content": "Verbindungstest: Setze ok auf true."
                    if name == "probe"
                    else "Beispiel",
                },
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": {"name": name, "strict": True, "schema": schema},
            },
        }
        service._validate(body)
        examples.append((body, answer))
    return examples, request


def load_tokenizer(source):
    # Exclude unverified sidecars from automatic discovery, even in a full snapshot.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name in FILES:
            path = source / name
            require(path.is_file() and path.stat().st_size <= 32 * 1024**2)
            (root / name).write_bytes(path.read_bytes())
        prepare.verify(root, {name: prepare.TARGET[name] for name in FILES})
        config = review.parse((root / "config.json").read_bytes())
        generation = review.parse((root / "generation_config.json").read_bytes())
        from transformers import AutoTokenizer

        tokenizer = AutoTokenizer.from_pretrained(
            root, local_files_only=True, trust_remote_code=False, token=False
        )
        return tokenizer, config["text_config"]["vocab_size"], generation["eos_token_id"]


def json_vocabulary(xgr, tokenizer, size):
    """Mirror vLLM's JSON path. Keep vocabulary positions but blank all special tokens."""
    info = xgr.TokenizerInfo.from_huggingface(tokenizer, vocab_size=size)
    special = {i for i, token in tokenizer.added_tokens_decoder.items() if token.special}
    vocab = [""] * size
    for word, index in tokenizer.get_vocab().items():
        if index < size and index not in special:
            vocab[index] = word
    return xgr.TokenizerInfo.from_vocab_and_metadata(vocab, info.dump_metadata())


def accepts(xgr, grammar, tokenizer, content, budget, stops):
    tokens = tokenizer.encode(content, add_special_tokens=False)
    if not 0 < len(tokens) < budget:
        return False
    for stop in stops:
        matcher = xgr.GrammarMatcher(grammar, override_stop_tokens=stops)
        if not (
            all(matcher.accept_token(token) for token in tokens)
            and matcher.is_completed()
            and not matcher.is_terminated()
            and matcher.accept_token(stop)
            and matcher.is_terminated()
        ):
            return False
    return True


def replay(xgr, grammar, tokenizer, answer, budget, stops):
    require(accepts(xgr, grammar, tokenizer, service._encode(answer).decode(), budget, stops))
    wrong = tokenizer.encode('{"wrong":true}', add_special_tokens=False)
    matcher = xgr.GrammarMatcher(grammar, override_stop_tokens=stops)
    require(any(not matcher.accept_token(token) for token in wrong))


def reordered(content, schema):
    """Diagnostic for validated job answers. Keep all values and list order."""
    data = service._parse(content, ValueError())
    (key,) = data
    fields = schema["properties"][key]["items"]["properties"]
    rows = [{field: row[field] for field in fields} for row in data[key]]
    return json.dumps({key: rows}, ensure_ascii=False)


def check(request_path, source, result_path=None):
    raw = review.read(request_path)
    examples, request = cases(raw)
    answers = []
    context = service.CONTEXT
    probe_tokens = None
    if result_path:
        result = review.read(result_path)
        answers, _ = review.validate_result(result, request, raw)
        stats = review.parse(result).get("telemetry", {})
        context = review.context_limit(stats)
        probe_tokens = stats.get(
            "probe_input_tokens", stats.get("model", {}).get("probe_input_tokens")
        )
    inference.offline()
    os.environ["CUDA_VISIBLE_DEVICES"] = ""
    require(version("xgrammar") == "0.2.9" and version("transformers") == "5.27.0")
    tokenizer, size, stops = load_tokenizer(source)
    require(stops == [200001, 200008])
    import xgrammar as xgr

    compiler = xgr.GrammarCompiler(json_vocabulary(xgr, tokenizer, size), max_threads=1)
    grammars = {}
    counts = []
    matched = reordered_only = 0
    for index, (body, answer) in enumerate(examples):
        # The three partner examples are independent of this JobFINDER run.
        is_probe = index == len(review.IDS)
        limit = context if index < len(review.IDS) or is_probe else service.CONTEXT
        count = len(inference.prompt(tokenizer, body, limit))
        if index < len(answers) and "input_tokens" in answers[index]:
            require(answers[index]["input_tokens"] == count)
        if is_probe and probe_tokens is not None:
            require(probe_tokens == count)
        counts.append(count)
        schema = body["response_format"]["json_schema"]["schema"]
        service._reply(service._encode(answer).decode(), schema)
        key = service._encode(schema).decode()
        if key not in grammars:
            xgr.Grammar.from_json_schema(key)
            grammars[key] = compiler.compile_json_schema(key, any_whitespace=True, separators=None)
        replay(xgr, grammars[key], tokenizer, answer, body["max_tokens"], stops)
        if index < len(answers):
            content = answers[index]["content"]
            if accepts(xgr, grammars[key], tokenizer, content, body["max_tokens"], stops):
                matched += 1
            elif accepts(
                xgr, grammars[key], tokenizer, reordered(content, schema), body["max_tokens"], stops
            ):
                reordered_only += 1
    require(len(grammars) == 7)
    return counts[: len(review.IDS)], matched, reordered_only


def main(argv=None):
    parser = review.Parser(description="Glimmer-Antwortformate ohne Modell offline prüfen.")
    parser.add_argument("--request", type=Path, required=True, help="Vorlage aus review.py")
    parser.add_argument("--tokenizer", type=Path, required=True, help="Lokale Glimmer-Dateien")
    parser.add_argument("--result", type=Path, help="Zusätzlich die zugehörige result.json prüfen")
    args = parser.parse_args(argv)
    try:
        counts, matched, reordered_only = check(args.request, args.tokenizer, args.result)
    except (
        OSError,
        ValueError,
        TypeError,
        ImportError,
        RuntimeError,
        OverflowError,
        service.Failure,
    ):
        sys.exit("Prüfung fehlgeschlagen. Vorlage, Dateien und Paketversionen prüfen.")
    print(
        f"{len(counts)} Vorlagen mit {min(counts)} bis {max(counts)} Eingabetoken, insgesamt {sum(counts)}."
    )
    print("Probe und drei Partnerbeispiele geprüft. Alle sieben Antwortformate bestanden.")
    if args.result:
        print(f"Zusatzprüfung der Antworten · {matched} von {len(counts)} unverändert akzeptiert.")
        if matched != len(counts):
            print(
                f"Nach erneuter JSON-Ausgabe in Schema-Reihenfolge zusätzlich akzeptiert · {reordered_only}."
            )
            sys.exit("Mindestens eine Antwort passt nicht zur Grammatik oder zum Tokenlimit.")


if __name__ == "__main__":
    main()
