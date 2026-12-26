"""Select public release notes from the development changelog."""

import re


def version_order_key(version):
    major, minor, revision = version.split(".")
    return int(major), int(minor), revision.rstrip("0")


FIRST_RELEASE = version_order_key("0.2.9")


def public_release_sections(markdown):
    headings = list(re.finditer(r"(?m)^##[ \t]+([^\r\n]+)", markdown))
    for index, heading in enumerate(headings):
        version = re.match(r"^\[?v?(\d+\.\d+\.\d+)\]?(?=\s|$)", heading[1])
        if version and version_order_key(version[1]) >= FIRST_RELEASE:
            end = headings[index + 1].start() if index + 1 < len(headings) else len(markdown)
            yield version[1], heading[0], markdown[heading.end():end].strip()


def release_changelog(markdown):
    entries = [f"{heading}\n\n{notes}".rstrip() for _, heading, notes in public_release_sections(markdown)]
    return "# Release changelog\n" + ("\n" + "\n\n".join(entries) + "\n" if entries else "")


def notes_for_release(markdown, version):
    entries = [notes for current, _, notes in public_release_sections(markdown) if current == version]
    if len(entries) != 1 or not entries[0]:
        raise ValueError(f"Add exactly one nonempty '## v{version}' entry to the development changelog.")
    return entries[0]
