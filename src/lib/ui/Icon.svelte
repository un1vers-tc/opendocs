<!--
  Drawings that go before the words of a button or a message (Lucide, ISC).
  Always decoration: the words next to them say it, so they are hidden from
  screen readers. They grow with the text.
-->
<script lang="ts" module>
  import Archive from "@lucide/svelte/icons/archive";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Banknote from "@lucide/svelte/icons/banknote";
  import Bell from "@lucide/svelte/icons/bell-ring";
  import BookOpen from "@lucide/svelte/icons/book-open-text";
  import Check from "@lucide/svelte/icons/circle-check-big";
  import ChevronRight from "@lucide/svelte/icons/chevron-right";
  import Clock from "@lucide/svelte/icons/clock";
  import Cloud from "@lucide/svelte/icons/cloud";
  import Contact from "@lucide/svelte/icons/users-round";
  import Copy from "@lucide/svelte/icons/copy";
  import Download from "@lucide/svelte/icons/download";
  import FileText from "@lucide/svelte/icons/file-text";
  import FileType from "@lucide/svelte/icons/file-type";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Folders from "@lucide/svelte/icons/files";
  import History from "@lucide/svelte/icons/history";
  import Info from "@lucide/svelte/icons/info";
  import Lock from "@lucide/svelte/icons/lock-keyhole";
  import Numbers from "@lucide/svelte/icons/hash";
  import Palette from "@lucide/svelte/icons/palette";
  import Percent from "@lucide/svelte/icons/percent";
  import Person from "@lucide/svelte/icons/user-round";
  import Phone from "@lucide/svelte/icons/tablet-smartphone";
  import Redo from "@lucide/svelte/icons/redo-2";
  import Rule from "@lucide/svelte/icons/scale";
  import Shield from "@lucide/svelte/icons/shield-check";
  import Sparkles from "@lucide/svelte/icons/sparkles";
  import School from "@lucide/svelte/icons/graduation-cap";
  import Moon from "@lucide/svelte/icons/moon";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Plus from "@lucide/svelte/icons/plus";
  import Prices from "@lucide/svelte/icons/hammer";
  import Quote from "@lucide/svelte/icons/calculator";
  import Receipt from "@lucide/svelte/icons/receipt-euro";
  import Send from "@lucide/svelte/icons/send";
  import Settings from "@lucide/svelte/icons/settings";
  import Sheet from "@lucide/svelte/icons/sheet";
  import Sigma from "@lucide/svelte/icons/sigma";
  import Sun from "@lucide/svelte/icons/sun";
  import Trash from "@lucide/svelte/icons/trash-2";
  import Truck from "@lucide/svelte/icons/truck";
  import Undo from "@lucide/svelte/icons/undo-2";
  import Warn from "@lucide/svelte/icons/triangle-alert";
  import X from "@lucide/svelte/icons/x";

  const icons = {
    archive: Archive,
    back: ArrowLeft,
    money: Banknote,
    remind: Bell,
    pad: BookOpen,
    ok: Check,
    go: ChevronRight,
    clock: Clock,
    cloud: Cloud,
    clients: Contact,
    copy: Copy,
    save: Download,
    doc: FileText,
    template: FileType,
    open: FolderOpen,
    documents: Folders,
    backup: History,
    info: Info,
    lock: Lock,
    numbers: Numbers,
    colors: Palette,
    taxes: Percent,
    person: Person,
    devices: Phone,
    redo: Redo,
    law: Rule,
    privacy: Shield,
    ai: Sparkles,
    school: School,
    moon: Moon,
    edit: Pencil,
    add: Plus,
    prices: Prices,
    quote: Quote,
    invoice: Receipt,
    send: Send,
    settings: Settings,
    sheet: Sheet,
    sum: Sigma,
    sun: Sun,
    remove: Trash,
    note: Truck,
    undo: Undo,
    warn: Warn,
    close: X,
  } as const;

  export type IconName = keyof typeof icons;
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    /** In `em`: 1.25 is a little taller than the words. */
    size?: number;
    stroke?: number;
  }

  let { name, size = 1.25, stroke = 2 }: Props = $props();
  const Drawing = $derived(icons[name]);
</script>

<Drawing size="{size}em" strokeWidth={stroke} aria-hidden="true" focusable="false" />
