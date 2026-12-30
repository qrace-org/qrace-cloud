# Contributing to qrace-ui

[qrace's page for contributors](https://github.com/qrace-org/qrace/blob/main/CONTRIBUTING.md) holds here too: how code,
documentation, commits and changelog entries are written, and who develops it. This page has what differs.

## Checks

```shell
npm ci
npm run lint
npm run check:api
npm run build
npm test -- --run
```

The build checks the types first.

## Words

The pages are an interface, not a text to read:

- **Names** are the standard ones that people know from GitHub or Google Cloud. Menu items, headings, tabs, columns and labels are
  one word, or two if one would be unclear. What the page says already is not said again: a chip's page has "Parameters", not
  "Chip parameters".
- **A heading says by itself what is open**: "Time request", not "Time". Above a name that somebody gave stands what it is the
  name of, as "Project" in a `RecordTitle`, and a question says it too: "Delete token “Laptop”?".
- **No sentence** stands below a heading, a field or a button. What someone could not know goes in an `InfoTooltip`.
- **What stays visible** are errors, what happens if something that cannot be undone is confirmed, in one sentence, and that a
  new token is shown once.
- **Buttons** are verbs. Known icons, such as copy, close and more (⋯), may stand alone, with a tooltip and a label for screen
  readers.
- **Data** goes in columns, as Type, Project and Amount, and never in a sentence. An empty list says "No tokens".
- **Numbers and times** are short: "2 h", "5 min ago". There is no full stop after labels and short messages.

## Tests in a browser

They sign in to a real cloud. `playwright/cloud/start.ts` starts it for them, with a backend that has a simulated chip and a
sign-in that believes any email, and stops it all in the end. It needs `qrace`, as the [README](./README.md#try-it) installs
it, and the tests need a browser:

```shell
npx playwright install chromium
npm run e2e
```

To test with a `qrace` that you built yourself, name the folders of its programs `qrace`, `qrace-backend` and `qrace-cloud`:

```shell
QRACE_PROGRAMS=<folder>:<folder> npm run e2e
```

## See a change at once

Start a cloud that expects people at the address of the development server, and that server in another terminal. It shows each
change as you save it, at <http://127.0.0.1:5173>:

```shell
npm run cloud -- http://127.0.0.1:5173
npm run dev
```

## Another version of qrace

The types are made from the description of the cloud's API in `openapi/`, which is that of the version in
`openapi/qrace-version`. Today it is that of qrace's `main` after that version, so the README and `.gitlab-ci.yml` ask for a later
one (`>`). To work with another version, install it, write both again, and ask for just that one (`==`):

```shell
qrace cloud openapi > openapi/openapi.json
echo <version> > openapi/qrace-version
npm run generate:api
```

Change the version in the README too, and say so in the changelog.

## Bring a page back from `old/`

`old/` has the paths of the repository below it, so a page returns to where it was:

1. Move its files with `git mv` in a commit of their own, so that `git log --follow` finds who wrote them.
2. Then change them to use the cloud's API. Leave out what the cloud does not need.
3. Add tests of its own: one in a browser, and those of its parts that are easier to test alone.

If a page lacks something in the API, add it to `qrace-cloud`. Do not work around it here.

Branches are merged, and never squashed. [CREDITS.md](./CREDITS.md) keeps every name in it, also when a page is written anew.
