<!-- Drawings of the ribbon (Lucide, ISC); apart from Icon.svelte so that they load with the editor only. -->
<script lang="ts" module>
  import Undo from "@lucide/svelte/icons/undo-2";
  import Redo from "@lucide/svelte/icons/redo-2";
  import Bold from "@lucide/svelte/icons/bold";
  import Italic from "@lucide/svelte/icons/italic";
  import Underline from "@lucide/svelte/icons/underline";
  import Strike from "@lucide/svelte/icons/strikethrough";
  import Left from "@lucide/svelte/icons/text-align-start";
  import Center from "@lucide/svelte/icons/text-align-center";
  import Right from "@lucide/svelte/icons/text-align-end";
  import Justify from "@lucide/svelte/icons/text-align-justify";
  import Bullets from "@lucide/svelte/icons/list";
  import Numbers from "@lucide/svelte/icons/list-ordered";
  import Outdent from "@lucide/svelte/icons/list-indent-decrease";
  import Indent from "@lucide/svelte/icons/list-indent-increase";
  import Find from "@lucide/svelte/icons/search";
  import Spelling from "@lucide/svelte/icons/spell-check";
  import Ai from "@lucide/svelte/icons/sparkles";
  import Summary from "@lucide/svelte/icons/scan-text";
  import Image from "@lucide/svelte/icons/image";
  import Alt from "@lucide/svelte/icons/captions";
  import Table from "@lucide/svelte/icons/table";
  import Row from "@lucide/svelte/icons/between-horizontal-start";
  import Col from "@lucide/svelte/icons/between-vertical-start";
  import NoRow from "@lucide/svelte/icons/rows-3";
  import NoCol from "@lucide/svelte/icons/columns-3";
  import NoTable from "@lucide/svelte/icons/trash-2";
  import Link from "@lucide/svelte/icons/link";
  import Unlink from "@lucide/svelte/icons/link-off";
  import Code from "@lucide/svelte/icons/braces";
  import Rule from "@lucide/svelte/icons/minus";
  import Page from "@lucide/svelte/icons/settings-2";
  import Header from "@lucide/svelte/icons/panel-top";
  import Footer from "@lucide/svelte/icons/panel-bottom";
  import Hash from "@lucide/svelte/icons/hash";
  import School from "@lucide/svelte/icons/graduation-cap";
  import SaveAs from "@lucide/svelte/icons/download";
  import History from "@lucide/svelte/icons/history";
  import Docx from "@lucide/svelte/icons/file-text";
  import Dotx from "@lucide/svelte/icons/file-type";
  import Pdf from "@lucide/svelte/icons/file-down";
  import Html from "@lucide/svelte/icons/file-code";

  const icons = {
    undo: Undo,
    redo: Redo,
    bold: Bold,
    italic: Italic,
    underline: Underline,
    strike: Strike,
    left: Left,
    center: Center,
    right: Right,
    justify: Justify,
    bullets: Bullets,
    numbers: Numbers,
    outdent: Outdent,
    indent: Indent,
    find: Find,
    spelling: Spelling,
    ai: Ai,
    summary: Summary,
    image: Image,
    alt: Alt,
    table: Table,
    row: Row,
    col: Col,
    noRow: NoRow,
    noCol: NoCol,
    noTable: NoTable,
    link: Link,
    unlink: Unlink,
    code: Code,
    rule: Rule,
    page: Page,
    header: Header,
    footer: Footer,
    hash: Hash,
    school: School,
    saveAs: SaveAs,
    history: History,
    docx: Docx,
    dotx: Dotx,
    pdf: Pdf,
    html: Html,
  } as const;

  export type ToolIconName = keyof typeof icons;
</script>

<script lang="ts">
  let { name }: { name: ToolIconName } = $props();
  const Drawing = $derived(icons[name]);
</script>

<Drawing size="1.375rem" strokeWidth={2} aria-hidden="true" focusable="false" />
