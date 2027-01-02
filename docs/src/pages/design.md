# Design of the pages

The pages are a React app of static files, in the folder `ui`. A cloud serves them at `/` of its address, beside its API at `/api/v1`, and
everything that a page shows comes from that API. There is no server of its own and no address to set.

## Where things are

```
playwright/         the tests in a browser
  cloud/            starts the cloud that they use
pictures/           takes the pictures of this documentation
src/
  main.tsx          puts the app in the page
  app.tsx           the app
  router.tsx        which page is at which address
  index.css         the colours, light and dark
  pages/            one file or folder for each page
  components/       parts that several pages share, such as a calibration
    layouts/        the bars around the pages
    ui/             the small ones, such as buttons and tables
  hooks/            hooks that know no page
  lib/api/          asks the cloud
  lib/              the rest that several pages share
```

**A component lives next to the only place that uses it**, and moves out when a second one needs it:

1. A page is `src/pages/<page>.tsx`, or `src/pages/<page>/index.tsx` if it has parts of its own.
2. Those parts are in `src/pages/<page>/components/`, and the same holds for theirs.
3. What two pages use goes to `src/components/`, or to `ui/` there if it is as small as a button, and then knows neither.

So a page is deleted with its folder, and the path of a component says what a change to it can break. Two pages may have parts
that are much alike: that is cheaper than one part that serves both and fits neither.

`src/__tests__/styleguide.test.ts` checks this and other rules that eslint cannot, such as that a function's name starts with a
verb. `fixtures/styleguide-baseline.txt` beside it lists what broke a rule before the rule was there, and may only get shorter.

## Asking the cloud

- **`lib/api/client.ts`** is the only file that speaks HTTP. An answer that says what is wrong is thrown as a `CloudError`.
- **`lib/api/<resource>.ts`** has what pages ask of one part of the API, such as `healthQuery`.
- **A page asks through react-query**: `useSuspenseQuery` to read and `useMutation` to change. It never calls `fetch`. So
  pages share what was answered, and a page is only shown once it has its answers.
- **An answer that fails** is shown by `pages/error-alert.tsx` in place of the page, inside the bars if they have theirs. If
  nobody is signed in, it sends them to the sign-in, which leads back to the same address.
- **`lib/api/events.ts` hears what changes** in the cloud, and has react-query ask again for what that touches. A page does
  nothing for it. Only calibrations are asked for again by time, as no event tells that one began. A hidden tab does not listen,
  and catches up when it is shown. A new kind of query gets its place in the list there.

`lib/api/schema.d.ts` is made from `api/openapi/openapi.json` by `npm run generate:api`, and is never edited. A page that asks for
something that the cloud lacks does not build.

What is neither the cloud's nor part of the address, such as whether the page is dark, is in the store of `lib/app-state.ts`, or in
one of the page that alone needs it.

## What a cloud lets its pages do

A cloud tells browsers to load nothing from anywhere else (`Content-Security-Policy: default-src 'self'`), and to run no code
but its own files and WebAssembly. Fonts and pictures are therefore files of the build, and never `data:` addresses or links to
other sites, and a page has no `<script>` or `<style>` with content in it. The development server does not say so, so look at a
part in a cloud too.

Radix keeps a page still behind a dialog or a menu with the package `react-style-singleton`, which adds a `<style>`. The build
puts `lib/style-singleton.ts` in its place, which makes a style sheet from the script, as the policy allows. Its select adds
another `<style>`, which `vite.config.ts` takes out. Zod would make functions from text, so schemas import it from `lib/zod.ts`,
which has it do without.

`QasmEditor` is in a shadow root, where CodeMirror brings its styles from the script as well. `index.css` does not reach it there, so its
look is in `lib/qasm/editor-theme.ts`.

`lib/qasm/language-server.ts` gives that editor [qrace's language server](https://qrace-org.github.io/qrace/sdk/reference/language-server.html),
which marks mistakes, finishes words, shows what a name is, and formats. It runs in the page as WebAssembly. What only the chip
can say, such as that it has too few qubits, comes from the cloud once the circuit is run.

`lib/qasm/draw-circuit.ts` has the same server draw a circuit, so nothing of it leaves the page. The page does not take the SVG as it
comes: it copies the shapes and the words of it, each with the attributes on a list, so that no text of a circuit becomes markup or
a script.

## The editor of the page Run

- **`pages/run/components/workspace.tsx`** joins the parts: the list of files, the editors of those that are open, and the panel with
  results and jobs. `react-resizable-panels` makes them as wide as one drags them.
- **`pages/run/run-page-state.ts`** is what the browser remembers of it, such as which files are open and where the panel is. The
  address says which job is open.
- **`lib/shared-file/content.ts`** keeps an editor and its file in the cloud the same, a second after the last key, with
  `@codemirror/collab`. [The cloud](../cloud/design.md#files) puts the changes of all who write in one order.
  What the cloud does not take, it sends again, also once another page is shown. The browser asks before the tab is closed meanwhile,
  and the page before the file is.
- **`lib/shared-file/catch-up.ts`** brings an editor up to date that was away for so long that the cloud forgot what each change was. It
  compares whole lines.
- **`lib/shared-file/cursors.ts`** shows where the others write.
- **A file that is open keeps its editor** while another is in front, and so what can be undone. It is asked for once it is shown.
- **Two circuits are compared** by `@codemirror/merge`, in a shadow root as well.
- **`SplitPane`** is what one opens beside the editor, or below it on a phone: one thing at a time, which `run-page-state.ts` names.
- **`CircuitView`** draws the file in front in it, again after each pause in typing. The files that it includes are put in place of
  their `include` first, and it draws again once one of them changes. While there is a mistake, it keeps the last circuit, dimmed,
  and where there is no circuit it says why.
- **`TutorialsView`** shows the tutorials in it, from the folders in `ui/tutorials`. `tutorials.ts` reads them as the pages are built.
  A tutorial suggests: it never checks or limits what one writes, and stays open as one goes on. Its programs are opened as new files.
- **`lib/markdown.ts`** reads the little of Markdown that they use, as elements of the page and never as HTML.
- **`lib/qasm/includes.ts`** finds the files that a circuit includes, each beside the one that includes it, as `qrace` does on a disk.
  A chip gets them by name, so two files of one name in different folders cannot both be included.
- **The job of somebody else** shows an administrator whose it is and how large, and can only be cancelled, as the cloud gives no more of it.
- **The raw data of a job** comes one measurement at a time, and only once it is asked for, as its file may be large. `components/charts/`
  has the charts that calibrations draw with too.
- **Run** saves the file, has the chip's cloud check it, keeps a version of it, and makes a job that names that version. Without room
  for one, or if another member has changed the file since it was checked, the job names none.
- **`StorageWarning`** is above the editor for as long as another version of the file in front has no room.

`EventCalendar` is FullCalendar 7, which brings its styles as files. `event-calendar.css` gives it the colours of the pages.

## How it looks

- **Tailwind**, with the parts of [shadcn/ui](https://ui.shadcn.com) copied to `components/ui/`, to be changed there.
- **Colours have names** such as `bg-background`, from `tailwind.config.js` and `index.css`, and are never written out. The
  class `dark` on the document changes them all. `primary` is for what is filled, as a button. Text has `link` and an outline has
  `ring`, as `primary` is too dim for them in the dark.
- **Green is for the main action, for focus and for what is chosen**, orange (`signal`) for the rare thing to notice, and red
  for errors and for what destroys, as Delete, Remove and Leave. Text reaches a contrast of 4.5 to 1, light and dark, so these
  are shades of the logo's two colours.
- **`cn()`** of `lib/utils.ts` joins class names that depend on something.
- **A state**, such as online, pending or failed, is always a `StatusBadge`, or its `StatusIcon` where there is no room, so it
  looks the same on every page. A new state gets its line in the list there.
- **What the API calls a device, the pages call a chip**, in all that people read and in their addresses. [How they
  say it](../../../CONTRIBUTING.md#words) is short.
- **Forms** use react-hook-form with a zod schema, **charts** visx, **times** luxon, and **icons** lucide-react.
- **A form** opens in the panel at the side when a button asks for it, and has a `FormRow` for each field.
- **All that people ask for** is asked with the one form on the page of the requests. `makeRequestAddress` gives the address that
  opens it, so other pages link to it and people can send each other the link.
- **A list of records** is a `DataTable` across the page, with its columns in `columns.tsx`. It has a search, and a click on a
  row opens the panel at the side with more of it.
- **A list may be longer than the cloud gives at once**, which is 200 entries. `getWholeList` reads it whole. Jobs and calibrations
  only ever get more, so their tables load the next part once one comes to the last page, searches or sorts.
- **Who is in a project** is in `ProjectMembers`, for its members and for administrators. Only the owner can change it there, and an
  administrator can transfer the project if its owner is disabled.
- **What only administrators see** is below `/admin`, where `AdminOnly` keeps others out, and in the group "Administration" of the menu.
- **A page** begins with a `PageHeader`, which has the one main button at its right.
- **One's own personal project** is called "Personal" everywhere, and that of somebody else by their email, as in the cloud.
  `projectsQuery` and `useNamedRequests` see to it.
- **What is encrypted** has a lock behind its name, which `ProjectName` and `JobLock` show. Nothing of a project has one while
  something of it is still in the clear somewhere. `ProjectLock` stands in place of what one cannot open yet, and says what to do.
- **A word that not everyone knows**, such as T1, has an `InfoTooltip` beside it. The words that several pages explain are in
  `lib/explanations.ts`.
- **An icon that stands alone** is an `IconButton`, whose `aria-label` is also its tooltip.
- **What cannot be undone** asks first with a `ConfirmDialog`, in one sentence that says what happens.

## Tests

| What | Where | With |
| --- | --- | --- |
| A part alone | `__tests__` beside it | vitest, in happy-dom |
| A page and the cloud | `playwright/*.spec.ts` | Playwright, in Chromium |

The tests in a browser share one cloud, which keeps what they did until the last has run. So a test makes what it needs, and
signs in with an email of its own. `playwright/cloud/start.ts` starts the cloud with an empty database, the runner, and
`sign-in.ts`, which speaks OpenID Connect as a university's sign-in does, with a key that is new each time.
