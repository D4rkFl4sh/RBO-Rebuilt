# Public Release Checklist

Do not switch the GitHub repository to public until every applicable item is reviewed.

## Repository and history
- [ ] Inspect every tracked file.
- [ ] Inspect the complete Git history, including deleted files and large-file objects.
- [ ] Check branches, tags, releases, GitHub Actions artifacts, and issue attachments.
- [ ] Confirm no original game content, dumps, proprietary binaries, or user installation data are present.
- [ ] Confirm no secrets, access tokens, private URLs, or personal data are present.

## Licensing
- [ ] Replace the MIT `LICENSE` placeholders with the correct year and copyright holder(s).
- [ ] Confirm every published source file is original or appropriately licensed.
- [ ] Complete `THIRD_PARTY_NOTICES.md`.
- [ ] Review dependency licenses and notices.
- [ ] Review contributor terms and ownership expectations.

## Project identity and legal review
- [ ] Review the name and trademark disclaimer.
- [ ] Review reverse-engineering and interoperability work for applicable jurisdictional requirements.
- [ ] Review relevant game license terms.
- [ ] Confirm README does not imply official affiliation or endorsement.
- [ ] Obtain legal review where appropriate.

## Engineering
- [ ] CI passes on supported platforms.
- [ ] Build instructions are reproducible.
- [ ] Tests pass.
- [ ] Compatibility claims have evidence and test details.
- [ ] Security reporting instructions are valid.
- [ ] Release artifacts contain project code only and no game assets.

## GitHub settings
- [ ] Enable appropriate branch protection.
- [ ] Require review for changes to legal policy and release workflows.
- [ ] Configure issue templates and security contact.
- [ ] Review Actions permissions and secret access.
- [ ] Confirm repository visibility is intentionally changed by an authorized maintainer.
