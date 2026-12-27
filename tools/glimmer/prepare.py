"""Explicit, separate installation step. Never invoked by the application or serve.py."""

import argparse
import hashlib
import os
from pathlib import Path

import inference

TARGET = {
    "model-00001-of-00005.safetensors": "577b775ce43d7b3d25bc5e4ee0e7d816ec7ad5c0c9228e1381c6c8bb4c426ebc",
    "model-00002-of-00005.safetensors": "902df414111bb503977d1f9b37543d4bd4e97790344dfe4729e61f0952cb383d",
    "model-00003-of-00005.safetensors": "e7f1b594a42bf44e5777fd34736b5825ce87b7625dbc70d1577d95623d8dfddd",
    "model-00004-of-00005.safetensors": "8d18a0b35eaf0d2d4a0cb6d1bc4a5b5642e4659ae7e1e5b275006110d1aa8b4b",
    "model-00005-of-00005.safetensors": "331a47e37b049a1bc10e1c37bcc30ae8558046618ec048a491d5fac7f3fad32b",
    "tokenizer.json": "c9dbee66967b58f31a7c27f723c3760da3526ccd0427578e8905b0abb0031c4d",
}
ASSISTANT = {
    "model.safetensors": "afc273ea55477d3a64e32082ad3b06f4b55004146d4f7e96e4f990eef0a07cfe"
}


def verify(directory, expected):
    for name, digest in expected.items():
        with (directory / name).open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
                raise ValueError(f"Prüfsumme stimmt nicht für {name}.")


def prepare(*, download=False):
    os.environ.update(HF_HUB_DISABLE_TELEMETRY="1", HF_HUB_DISABLE_IMPLICIT_TOKEN="1")
    from huggingface_hub import snapshot_download

    for repo, revision, expected in [
        (inference.MODEL, inference.REVISION, TARGET),
        (inference.MODEL + "-assistant", inference.DRAFT_REVISION, ASSISTANT),
    ]:
        root = Path(
            snapshot_download(
                repo_id=repo,
                revision=revision,
                token=False,
                local_files_only=not download,
                allow_patterns=[
                    "*.json",
                    "*.safetensors",
                    "chat_template.jinja",
                    "LICENSE",
                    "USAGE_POLICY.md",
                ],
                max_workers=3,
            )
        )
        required = ["config.json", "model.safetensors.index.json", "hf_quant_config.json"]
        if repo == inference.MODEL:
            required += [
                "chat_template.jinja",
                "tokenizer_config.json",
                "processor_config.json",
                "generation_config.json",
            ]
        if not all((root / name).is_file() for name in required):
            raise FileNotFoundError("Modelldateien unvollständig.")
        verify(root, expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--download",
        action="store_true",
        help="Modell und Assistent einmalig abrufen, ca. 19,3 GB.",
    )
    prepare(download=parser.parse_args().download)
    print("Glimmer, Tokenizer und Assistent sind vor Ort geprüft.")
