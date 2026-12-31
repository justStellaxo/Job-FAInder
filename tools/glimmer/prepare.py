"""Verify pinned model files locally. Downloads require a separate installation step."""

import argparse
import hashlib
import os
from pathlib import Path

MODEL = "meta-models/Muse-Glimmer-1.5-30B-NVFP4"
REVISION = "10be8b0abc62ea899ac715f7d9ad29517b203604"
DRAFT_REVISION = "29586efd3008f8df8f0c6fd573ec283e3cd85e43"

TERMS = {
    "LICENSE": "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
    "USAGE_POLICY.md": "d04f6dc1bba1bdef906c089b0e1b773dbdcc2189165f8ee776ba8f54081056af",
}
TARGET = {
    **TERMS,
    "chat_template.jinja": "ea996e9c9830d740c1527fbd51a3dd88ef2633bbfce9a6e969b2d617af5f5be3",
    "config.json": "9d3946613433099a0ef754071e75d04ffec69cc844d839bd2c91602bc9fa869e",
    "generation_config.json": "2d4f50d0d337945659503d0f6398e624cb38b7d43f9efb61272dac9851c6cff9",
    "hf_quant_config.json": "40ee23b2b9371dd31100261f0e070316a8b95f3e7675224fc7716bebe1fc87d8",
    "model.safetensors.index.json": "a2fa2095e1b2ee844f0f03075c9672191a03893433689fe7b1b77197707e309a",
    "processor_config.json": "784f0c92dc2a04ba1656d5b7f76be180d3d53a28eb20be83d1b11f8bee6849f8",
    "qat_quantization_spec.json": "aac15dad631f6ffce224498f9621789baa22209c10be31049cac835bb39d32bf",
    "tokenizer_config.json": "69a5398d64dd4b539c8dda2cd66a36397950241d6846acd3e24c75ef3586137f",
    "model-00001-of-00005.safetensors": "577b775ce43d7b3d25bc5e4ee0e7d816ec7ad5c0c9228e1381c6c8bb4c426ebc",
    "model-00002-of-00005.safetensors": "902df414111bb503977d1f9b37543d4bd4e97790344dfe4729e61f0952cb383d",
    "model-00003-of-00005.safetensors": "e7f1b594a42bf44e5777fd34736b5825ce87b7625dbc70d1577d95623d8dfddd",
    "model-00004-of-00005.safetensors": "8d18a0b35eaf0d2d4a0cb6d1bc4a5b5642e4659ae7e1e5b275006110d1aa8b4b",
    "model-00005-of-00005.safetensors": "331a47e37b049a1bc10e1c37bcc30ae8558046618ec048a491d5fac7f3fad32b",
    "tokenizer.json": "c9dbee66967b58f31a7c27f723c3760da3526ccd0427578e8905b0abb0031c4d",
}
ASSISTANT = {
    **TERMS,
    "config.json": "f9fc7c8777e92da5c9802b34b0940f57500080cb78f413ac59a867b2c6e45b53",
    "hf_quant_config.json": "fcb7a7553b54ad019a26b22b97ec0adac44c7144d0504f1f1ff124e17acfb397",
    "model.safetensors.index.json": "0d7703c703be551e4c570f26189fc97e44ab3d14f13a5d4ec10f80feb0c37bc2",
    "model.safetensors": "afc273ea55477d3a64e32082ad3b06f4b55004146d4f7e96e4f990eef0a07cfe",
}


def verify(directory, expected):
    for name, digest in expected.items():
        with (directory / name).open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
                raise ValueError(f"Prüfsumme stimmt nicht für {name}.")


def prepare(*, download=False):
    os.environ.update(HF_HUB_DISABLE_TELEMETRY="1", HF_HUB_DISABLE_IMPLICIT_TOKEN="1")
    from huggingface_hub import snapshot_download

    directories = []
    for repo, revision, expected in [
        (MODEL, REVISION, TARGET),
        (MODEL + "-assistant", DRAFT_REVISION, ASSISTANT),
    ]:
        root = Path(
            snapshot_download(
                repo_id=repo,
                revision=revision,
                token=False,
                local_files_only=not download,
                allow_patterns=list(expected),
                max_workers=3,
            )
        )
        verify(root, expected)
        directories.append(str(root.resolve(strict=True)))
    return tuple(directories)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--download",
        action="store_true",
        help=(
            "Modell und Assistent einmalig abrufen, ca. 19,3 GB. "
            "Mit --engine llama rund 18,4 GB (ohne DFlash-2 rund 16,5 GB)."
        ),
    )
    parser.add_argument(
        "--engine",
        choices=("vllm", "llama"),
        default="vllm",
        help="Betriebsweg, für den geladen und geprüft wird (Vorgabe vllm).",
    )
    parser.add_argument(
        "--dflash",
        action=argparse.BooleanOptionalAction,
        help="Nur mit --engine llama. DFlash-2 mitladen und prüfen (Vorgabe an).",
    )
    options = parser.parse_args()
    if options.engine != "llama" and options.dflash is not None:
        parser.error("--dflash gilt nur mit --engine llama. Mit vLLM ist DFlash-2 immer dabei.")
    if options.engine == "llama":
        import llamacpp

        dflash = llamacpp.DFLASH if options.dflash is None else options.dflash
        try:
            if options.download:
                llamacpp.check_system()
            llamacpp.prepare(
                download=options.download,
                dflash=dflash,
                say=lambda text: print(text, flush=True),
            )
        except llamacpp.InferenceError:
            raise SystemExit(
                "Das System ist zu alt für die feste llama.cpp-Laufzeit. "
                f"Nötig sind mindestens glibc {llamacpp.GLIBC[0]}.{llamacpp.GLIBC[1]} "
                f"und {llamacpp.GLIBCXX} (zum Beispiel ab Ubuntu 24.04 oder Debian 13)."
            ) from None
        except ValueError as error:
            raise SystemExit(str(error)) from None
        except OSError:
            raise SystemExit(
                "Dateien fehlen oder sind nicht lesbar. Einmalig mit --download abrufen."
            ) from None
        if dflash:
            print(f"Glimmer INT4, DFlash-2 und llama.cpp {llamacpp.BUILD} sind vor Ort geprüft.")
        else:
            print(
                f"Glimmer INT4 (ohne DFlash-2) und llama.cpp {llamacpp.BUILD} sind vor Ort geprüft."
            )
    else:
        prepare(download=options.download)
        print("Glimmer, Tokenizer und Assistent sind vor Ort geprüft.")


if __name__ == "__main__":
    main()
