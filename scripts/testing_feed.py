"""Read-only WSGI route for a separate distribution host. No GitHub access."""
import hashlib
import hmac
import os
import re
from pathlib import Path
from wsgiref.util import FileWrapper

ROUTE = re.compile(r"/testing/[0-9a-f]{64}/(?:manifest\.json|manifest\.sig|core\.patch)")


def feed(directory, allowlist):
    root = Path(directory).resolve(strict=True)
    users = Path(allowlist).resolve(strict=True)
    if users.is_relative_to(root):
        raise ValueError("Keep the credential allowlist outside the feed")

    def app(env, respond):
        def reject(status):
            respond(status, [("Cache-Control", "no-store"), ("Content-Length", "0")])
            return []

        auth = re.fullmatch(r"Bearer ([A-Za-z0-9._~-]{16,512})", env.get("HTTP_AUTHORIZATION", ""))
        if not auth:
            return reject("401 Unauthorized")
        digest = hashlib.sha256(auth[1].encode("ascii")).hexdigest()
        try:
            permitted = users.read_text(encoding="ascii").splitlines()
        except (OSError, UnicodeError):
            return reject("503 Service Unavailable")
        if not any(hmac.compare_digest(digest, line.strip()) for line in permitted):
            return reject("401 Unauthorized")
        route = env.get("PATH_INFO", "")
        if env.get("REQUEST_METHOD") != "GET" or not ROUTE.fullmatch(route):
            return reject("404 Not Found")
        try:
            path = (root / route[1:]).resolve(strict=True)
            if not path.is_relative_to(root) or not path.is_file():
                return reject("404 Not Found")
            stream = path.open("rb")
        except OSError:
            return reject("404 Not Found")
        respond("200 OK", [("Content-Type", "application/octet-stream"),
                           ("Cache-Control", "private, no-store"),
                           ("Content-Length", str(os.fstat(stream.fileno()).st_size))])
        return FileWrapper(stream, 65536)

    return app


def application(env, respond):
    return feed(os.environ["RBO_FEED_ROOT"], os.environ["RBO_FEED_USERS"])(env, respond)
