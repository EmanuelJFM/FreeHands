"""Create one offline enrollment kit per ESP32. No board secrets go in public builds."""

from datetime import datetime, timedelta, timezone
from pathlib import Path
from hashlib import sha256
import argparse
import os
import secrets
import struct

import qrcode
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec


def generate(folder):
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    key = ec.generate_private_key(ec.SECP256R1())
    uid = secrets.token_bytes(8)
    password = secrets.token_hex(12)
    claim = secrets.token_hex(32)
    name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "freehands.local")])
    now = datetime.now(timezone.utc)
    cert = (
        x509.CertificateBuilder()
        .subject_name(name)
        .issuer_name(name)
        .public_key(key.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(now - timedelta(days=1))
        .not_valid_after(now + timedelta(days=1825))
        .add_extension(
            x509.SubjectAlternativeName([x509.DNSName("freehands.local")]), False
        )
        .sign(key, hashes.SHA256())
    )
    pin = cert.fingerprint(hashes.SHA256()).hex()
    link = f"https://192.168.4.1:47371/#esp32.{pin}.{claim}"
    pem = cert.public_bytes(serialization.Encoding.PEM) + b"\0"
    pk = (
        key.private_bytes(
            serialization.Encoding.PEM,
            serialization.PrivateFormat.TraditionalOpenSSL,
            serialization.NoEncryption(),
        )
        + b"\0"
    )
    if len(pem) > 1024 or len(pk) > 512:
        raise ValueError("Certificado demasiado grande")
    data = struct.pack(
        "<4s8s32s24sHH1024s512s",
        b"FHO1",
        uid,
        sha256(claim.encode()).digest(),
        password.encode(),
        len(pem),
        len(pk),
        pem,
        pk,
    )
    (folder / "identity.private.bin").write_bytes(data.ljust(4096, b"\xff"))
    (folder / "setup.private.txt").write_text(
        f"Wi-Fi: FreeHands-{uid.hex()[:6]}\nWPA2: {password}\nFreeHands: {link}\n",
        encoding="utf-8",
    )
    qrcode.make(link).save(folder / "setup.private.png")
    print(
        "Kit privado creado. No compartas esta carpeta ni la reutilices en otra placa."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "directory", type=Path, help="Nueva carpeta privada para una única placa"
    )
    os.umask(0o077)
    generate(parser.parse_args().directory)
