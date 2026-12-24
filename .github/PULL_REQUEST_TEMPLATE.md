<!--
Thank you for sending a pull request!
If you used AI tools, add an "## AI usage" section that says which tools and what they helped with.
-->

## What does this change?

Tell the reviewer what is different now and which file to open first.

## Why?

Describe the problem you ran into or the thing that was missing.

## Fixes #
<!-- Write the issue number after the #. Delete the line above if there is no issue. -->

## How did you test it?

List the commands you ran and what you saw. Say so if there is something you could not try.

## Checklist

- [ ] I read `CONTRIBUTING.md`
- [ ] My pull request targets `dev` and my branch is up to date
- [ ] It does one thing and leaves unrelated files alone
- [ ] I ran `make check` and it passed
- [ ] I added a test for each bug fix or new behaviour
- [ ] I updated the documentation and `CHANGELOG.md` where needed
- [ ] There are no passwords, tokens or personal data in my changes
- [ ] My title and commits follow `CONTRIBUTING.md`

## Checks

These run on every pull request and all of them need to pass.

- [ ] `format`
- [ ] `lint`
- [ ] `test (ubuntu-latest)`
- [ ] `test (windows-latest)`
- [ ] `test (macos-latest)`
- [ ] `deny`
