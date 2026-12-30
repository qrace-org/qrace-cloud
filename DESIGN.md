# The design of qrace-ui

qrace-ui is a React app of static files. A cloud serves them at `/` of its address, beside its API at `/api/v1`, and
everything that a page shows comes from that API. There is no server of its own and no address to set.

## Where things are

```
openapi/            the description of the cloud's API, and the version of qrace it is from
playwright/         the tests in a browser
  cloud/            starts the cloud that they use
old/                what has not moved to qrace-cloud's API yet, outside the build
src/
  main.tsx          puts the app in the page
  app.tsx           the app
  index.css         the colours, light and dark
  pages/            one file or folder for each page
  components/ui/    parts that know no page
  hooks/            hooks that know no page
  lib/api/          asks the cloud
  lib/              the rest that several pages share
```

**A component lives next to the only place that uses it**, and moves out when a second one needs it:

1. A page is `src/pages/<page>.tsx`, or `src/pages/<page>/index.tsx` if it has parts of its own.
2. Those parts are in `src/pages/<page>/components/`, and the same holds for theirs.
3. What two pages use goes to `src/components/ui/`, and then knows neither.

So a page is deleted with its folder, and the path of a component says what a change to it can break. Two pages may have parts
that are much alike: that is cheaper than one part that serves both and fits neither.

`src/__tests__/styleguide.test.ts` checks this and other rules that eslint cannot, such as that a function's name starts with a
verb. `fixtures/styleguide-baseline.txt` beside it lists what broke a rule before the rule was there, and may only get shorter.

## Asking the cloud

- **`lib/api/client.ts`** is the only file that speaks HTTP. An answer that says what is wrong is thrown as a `CloudError`.
- **`lib/api/<resource>.ts`** has what pages ask of one part of the API, such as `healthQuery`.
- **A page asks through react-query**: `useQuery` to read and `useMutation` to change. It never calls `fetch`. So
  pages share what was answered, and know whether an answer is on its way or failed.

`lib/api/schema.d.ts` is made from `openapi/openapi.json` by `npm run generate:api`, and is never edited. A page that asks for
something that the cloud lacks does not build.

What is neither the cloud's nor part of the address, such as whether the page is dark, is in the store of `lib/app-state.ts`.

## What a cloud lets its pages do

A cloud tells browsers to load nothing from anywhere else (`Content-Security-Policy: default-src 'self'`). Fonts and
pictures are therefore files of the build, and never `data:` addresses or links to other sites, and a page has no `<script>`
or `<style>` with content in it. The development server does not say so, so look at a part in a cloud too.

`QasmEditor` and `EventCalendar` still add a `<style>` of their own, and look broken in a cloud. That has to be solved before a
page uses them.

## How it looks

- **Tailwind**, with the parts of [shadcn/ui](https://ui.shadcn.com) copied to `components/ui/`, to be changed there.
- **Colours have names** such as `bg-background`, from `tailwind.config.js` and `index.css`, and are never written out. The
  class `dark` on the document changes them all.
- **`cn()`** of `lib/utils.ts` joins class names that depend on something.
- **Forms** use react-hook-form with a zod schema, **charts** visx, **times** luxon, and **icons** lucide-react.
- **A list of records** is a `DataTable`, with its columns in `columns.tsx` and its filters in `filter-form.tsx`.

## Tests

| What | Where | With |
| --- | --- | --- |
| A part alone | `__tests__` beside it | vitest, in happy-dom |
| A page and the cloud | `playwright/*.spec.ts` | Playwright, in Chromium |

The tests in a browser share one cloud, which keeps what they did until the last has run. So a test makes what it needs, and
signs in with an email of its own. `playwright/cloud/start.ts` starts the cloud with an empty database, the backend, and
`sign-in.ts`, which speaks OpenID Connect as a university's sign-in does, with a key that is new each time.
