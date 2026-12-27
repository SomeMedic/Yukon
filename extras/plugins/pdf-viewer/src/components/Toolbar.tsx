import { Icon, LiquidGlass, TextInput } from "yukon/widgets";
import { PDF_BAR, railWidth } from "../chrome.ts";
import { parsePageInput } from "../keys.ts";
import { DIVIDER, ICON_ITEM, ITEM, ITEM_ACTIVE, ITEM_IDLE, PAPER, TOOLS, middleTruncate, pdfLabel, percent } from "../look.ts";
import { HIGHLIGHT_COLORS } from "../store.ts";
import type { DocumentStore } from "../store.ts";
import type { Paper, RowSetting, Tool } from "../types.ts";
import type { SetUi, Ui } from "../view-state.ts";

type Props = { doc: DocumentStore; ui: Ui; setUi: SetUi; onOriginal: () => void; onOpen: () => void };

const NARROW = 760;
const COMPACT_TOOLS: Tool[] = ["select", "highlight", "note", "ink"];

let hintTimer: ReturnType<typeof setTimeout> | null = null;

function scheduleHint(setUi: SetUi, label: string | null): void {
  if (hintTimer !== null) {
    clearTimeout(hintTimer);
    hintTimer = null;
  }
  if (!label) {
    setUi((current) => (current.hint ? { hint: null } : current));
    return;
  }
  hintTimer = setTimeout(() => {
    hintTimer = null;
    setUi({ hint: label });
  }, 420);
}

function IconButton(props: { id: string; icon: string; label: string; active?: boolean; color?: string; setUi: SetUi; onClick: () => void; children?: unknown }) {
  return (
    <div
      key={props.id}
      class={`${ICON_ITEM} relative ${props.active ? ITEM_ACTIVE : ITEM_IDLE}`}
      onClick={() => {
        scheduleHint(props.setUi, null);
        props.onClick();
      }}
      onHover={(event: { hovered: boolean }) => scheduleHint(props.setUi, event.hovered ? props.label : null)}
    >
      <Icon name={props.icon} size={15} color={props.color ?? (props.active ? "accent" : "foreground")} />
      {props.children ?? null}
    </div>
  );
}

function Counter(props: Props) {
  const { doc, ui, setUi } = props;
  const count = doc.sizes.length;
  if (ui.jump) {
    return (
      <div class="flex flex-row items-center h-8 w-[72px] px-2 rounded-full bg-surface border border-border">
        <TextInput
          value={ui.jumpText}
          placeholder={`${doc.page + 1}`}
          onChange={(value: string) => setUi({ jumpText: value })}
          onSubmit={(value: string) => {
            const page = parsePageInput(value, count);
            if (page !== null) doc.goToPage(page);
            setUi({ jump: false, jumpText: "" });
          }}
        />
      </div>
    );
  }
  return (
    <div
      class={`${ITEM} px-3 gap-4 ${ITEM_IDLE}`}
      onClick={() => {
        scheduleHint(setUi, null);
        setUi({ jump: true, jumpText: "", menu: false, colors: false });
      }}
      onHover={(event: { hovered: boolean }) => scheduleHint(setUi, event.hovered ? pdfLabel(doc.registry.language, "Go to page") : null)}
    >
      <div class="flex flex-row justify-center items-center min-w-[33px] h-[26px] px-1 rounded-[6px] bg-surface-hover border border-border">
        <div class="text-sm text-foreground font-medium">{count ? String(doc.page + 1) : "–"}</div>
      </div>
      <div class="text-sm text-foreground whitespace-nowrap">{count ? `${pdfLabel(doc.registry.language, "/")} ${count}` : ""}</div>
    </div>
  );
}

function ZoomPill(props: Props) {
  const { doc, setUi } = props;
  const zoom = doc.sizes.length ? doc.layout().zoom : doc.zoom;
  const label = doc.zoomMode === "fitWidth" ? "Width" : doc.zoomMode === "fitPage" ? "Page" : percent(zoom);
  return (
    <div class="flex flex-row items-center h-8 rounded-full">
      <IconButton id="zoom-out" icon="minus" label={pdfLabel(doc.registry.language, "Zoom out  ⌘−")} setUi={setUi} onClick={() => doc.zoomStep(-1)} />
      <div
        class={`${ITEM} ${doc.zoomMode === "fitWidth" || doc.zoomMode === "fitPage" ? "w-[88px]" : "w-[62px]"} ${ITEM_IDLE}`}
        onClick={() => {
          scheduleHint(setUi, null);
          doc.cycleZoom();
        }}
        onHover={(event: { hovered: boolean }) => scheduleHint(setUi, event.hovered ? pdfLabel(doc.registry.language, "Fit width, fit page or 100%") : null)}
      >
        <div class="text-sm font-medium text-foreground whitespace-nowrap">{pdfLabel(doc.registry.language, label)}</div>
      </div>
      <IconButton id="zoom-in" icon="plus" label={pdfLabel(doc.registry.language, "Zoom in  ⌘=")} setUi={setUi} onClick={() => doc.zoomStep(1)} />
    </div>
  );
}

function ToolPills(props: Props) {
  const { doc, ui, setUi } = props;
  const narrow = doc.viewport.width > 0 && doc.viewport.width < NARROW;
  const tools = narrow ? TOOLS.filter((entry) => COMPACT_TOOLS.includes(entry.tool)) : TOOLS;
  return (
    <div class="flex flex-row items-center gap-0.5">
      {tools.map((entry) => (
        <IconButton
          id={`tool-${entry.tool}`}
          icon={entry.icon}
          label={`${pdfLabel(doc.registry.language, entry.label)}  ${entry.key}`}
          active={doc.tool === entry.tool}
          setUi={setUi}
          onClick={() => {
            if (entry.tool === "highlight" && doc.tool === "highlight") {
              setUi({ colors: !ui.colors, menu: false });
              return;
            }
            doc.setTool(entry.tool);
            setUi({ colors: false, menu: false });
          }}
        >
          {entry.tool === "highlight" ? <div class={`absolute bottom-[5px] right-[6px] size-[6px] rounded-full bg-[${doc.color}]`} /> : null}
        </IconButton>
      ))}
    </div>
  );
}

function ModeSwitch(props: Props) {
  const { doc } = props;
  const item = (mode: "page" | "read", label: string) => (
    <div
      key={`mode-${mode}`}
      class={`flex flex-row items-center justify-center h-7 px-3 rounded-full cursor-pointer ${doc.mode === mode ? "bg-surface-hover" : ""}`}
      onClick={() => void doc.setMode(mode)}
    >
      <div class={doc.mode === mode ? "text-xs text-foreground font-medium" : "text-xs text-muted"}>{pdfLabel(doc.registry.language, label)}</div>
    </div>
  );
  return (
    <div class="flex flex-row items-center h-8 p-0.5 rounded-full border border-border">
      {item("page", "Page")}
      {item("read", "Read")}
    </div>
  );
}

function ReadControls(props: Props) {
  const { doc, setUi } = props;
  const papers: Paper[] = ["light", "sepia", "dark"];
  return (
    <div class="flex flex-row items-center gap-1">
      {papers.map((paper) => (
        <div
          key={`read-${paper}`}
          class={`${ITEM} px-3 gap-1.5 ${doc.readPaper === paper ? ITEM_ACTIVE : ITEM_IDLE}`}
          onClick={() => doc.setReadPaper(paper)}
        >
          <div class={`size-3 rounded-full border border-border bg-[${PAPER[paper].page}]`} />
          <div class={doc.readPaper === paper ? "text-xs text-accent font-medium" : "text-xs text-foreground"}>{pdfLabel(doc.registry.language, PAPER[paper].label)}</div>
        </div>
      ))}
      <div class={DIVIDER} />
      <IconButton id="read-smaller" icon="textformat.size.smaller" label={pdfLabel(doc.registry.language, "Smaller text")} setUi={setUi} onClick={() => doc.stepReadSize(-1)} />
      <div class="text-xs text-muted w-6 text-center">{`${doc.readSize}`}</div>
      <IconButton id="read-larger" icon="textformat.size.larger" label={pdfLabel(doc.registry.language, "Larger text")} setUi={setUi} onClick={() => doc.stepReadSize(1)} />
    </div>
  );
}

function ColorPopover(props: Props) {
  const { doc, setUi } = props;
  return (
    <div class="relative rounded-full overflow-hidden border border-border shadow-lg">
      <LiquidGlass radius={20} />
      <div class="relative flex flex-row items-center gap-1.5 p-1.5">
        {HIGHLIGHT_COLORS.map((color) => (
          <div
            key={`swatch-${color}`}
            class={`flex items-center justify-center size-7 rounded-full cursor-pointer ${doc.color === color ? "border-2 border-accent" : "border-2 border-transparent hover:border-border"}`}
            onClick={() => {
              doc.setColor(color);
              setUi({ colors: false });
            }}
          >
            <div class={`size-5 rounded-full bg-[${color}]`} />
          </div>
        ))}
      </div>
    </div>
  );
}

function MenuRow(props: { id: string; icon: string; label: string; checked?: boolean; danger?: boolean; onClick: () => void }) {
  return (
    <div key={props.id} class="flex flex-row items-center gap-2.5 h-8 px-2.5 rounded-lg cursor-pointer hover:bg-surface-hover" onClick={() => props.onClick()}>
      <Icon name={props.icon} size={14} color={props.danger ? "danger" : "muted"} />
      <div class={`flex-1 min-w-0 truncate text-sm ${props.danger ? "text-danger" : "text-foreground"}`}>{props.label}</div>
      {props.checked ? <Icon name="checkmark" size={12} color="accent" /> : null}
    </div>
  );
}

function Menu(props: Props) {
  const { doc, setUi } = props;
  const t = (label: string) => pdfLabel(doc.registry.language, label);
  const close = (run: () => void) => () => {
    setUi({ menu: false });
    run();
  };
  const rows: RowSetting[] = ["auto", 1, 2, 4, 8];
  const rowLabel = (row: RowSetting) => (row === "auto" ? "Auto" : row === 1 ? "Single page" : row === 2 ? "Two pages" : `${row} per row`);
  const papers: Paper[] = ["light", "sepia", "dark"];
  return (
    <div class="relative w-[272px] rounded-xl overflow-hidden border border-border shadow-lg">
      <LiquidGlass radius={12} />
      <div class="relative flex flex-col p-1.5 gap-0.5">
        <MenuRow id="menu-open" icon="folder" label={t("Open PDF…")} onClick={close(props.onOpen)} />
        <MenuRow id="menu-save-as" icon="square.and.arrow.down.on.square" label={t("Save a copy…")} onClick={close(() => void doc.save(true))} />
        <MenuRow id="menu-print" icon="printer" label={t("Print…")} onClick={close(() => void doc.print())} />
        <MenuRow id="menu-export" icon="doc.richtext" label={t("Export as Markdown…")} onClick={close(() => void doc.exportMarkdown())} />
        <MenuRow id="menu-ocr" icon="text.viewfinder" label={t("Recognize text on this page")} onClick={close(() => void doc.runOcr(doc.page))} />
        <div class="h-px bg-border my-1 mx-2" />
        <div class="px-2.5 pt-1 pb-0.5 text-xs text-muted">{t("Pages per row")}</div>
        {rows.map((row) => (
          <MenuRow key={`row-${row}`} id={`menu-row-${row}`} icon={row === "auto" ? "square.grid.2x2" : row === 1 ? "rectangle.portrait" : "rectangle.split.2x1"} label={t(rowLabel(row))} checked={doc.perRow === row} onClick={close(() => doc.setPerRow(row))} />
        ))}
        <MenuRow id="menu-cover" icon="book.closed" label={t("Show cover alone")} checked={doc.cover} onClick={close(() => doc.toggleCover())} />
        <MenuRow id="menu-r2l" icon="arrow.left" label={t("Right to left")} checked={doc.r2l} onClick={close(() => doc.toggleR2l())} />
        <div class="h-px bg-border my-1 mx-2" />
        <div class="px-2.5 pt-1 pb-0.5 text-xs text-muted">{t("Paper")}</div>
        {papers.map((paper) => (
          <MenuRow key={`paper-${paper}`} id={`menu-paper-${paper}`} icon="circle.lefthalf.filled" label={t(PAPER[paper].label)} checked={doc.paper === paper} onClick={close(() => doc.setPaper(paper))} />
        ))}
        <div class="h-px bg-border my-1 mx-2" />
        <MenuRow id="menu-original" icon="arrow.uturn.backward" label={t("Use the original PDF viewer")} onClick={close(props.onOriginal)} />
      </div>
    </div>
  );
}

export function Toolbar(props: Props) {
  const { doc, ui, setUi } = props;
  const reading = doc.mode === "read";
  const width = doc.viewport.width + railWidth(doc.sidebarTab, doc.sidebarOpen);
  const compact = width > 0 && width < 780;
  const narrow = width > 0 && width < 570;
  const tools = ui.tools && !ui.menu && !doc.find.open;
  const t = (label: string) => pdfLabel(doc.registry.language, label);
  const command = (name: string, icon: string, label: string, onClick: () => void, active = false) => (
    <IconButton id={name} icon={icon} label={t(label)} active={active} setUi={setUi} onClick={onClick} />
  );
  const edit = () => {
    if (doc.find.open) doc.closeFind();
    setUi({ tools: !tools, menu: false, colors: false });
  };
  return (
    <div class="absolute top-0 left-0 right-0">
      <div class={`relative flex flex-row items-center h-[${PDF_BAR}px] ${compact ? "px-2" : "px-4"} bg-surface`}>
        {command("sidebar", "sidebar.left", "Sidebar  ⇧⌥⌘S", () => doc.toggleSidebar(), doc.sidebarOpen)}
        {compact ? null : <div class="pl-5 min-w-[190px] text-[15px] font-medium text-foreground truncate">{middleTruncate(doc.name, Math.min(48, Math.floor((width - 600) / 9)))}</div>}
        <div class="flex-1" />
        {narrow ? null : command("previous", "chevron.up", "Previous page", () => doc.stepPage(-1))}
        <Counter {...props} />
        {narrow ? null : command("next", "chevron.down", "Next page", () => doc.stepPage(1))}
        {reading || narrow ? null : <div class="w-px h-[18px] bg-border mx-3 shrink-0" />}
        {reading || narrow ? null : <ZoomPill {...props} />}
        <div class="flex-1" />
        {command("tools", reading ? "textformat" : "pencil.tip", reading ? "Reading options" : "Markup and reading", edit, tools || doc.tool !== "select" || reading)}
        {command("menu", "ellipsis", "More", () => setUi({ menu: !ui.menu, colors: false, tools: false }), ui.menu)}
        {compact ? null : <div class="w-2" />}
        {command("find", "magnifyingglass", "Find  ⌘F", () => {
          setUi({ tools: false, menu: false, colors: false });
          if (doc.find.open) doc.closeFind();
          else doc.openFind();
        }, doc.find.open)}
        {narrow ? null : command("print", "printer", "Print…  ⌘P", () => void doc.print())}
        <IconButton id="save" icon="arrow.down.to.line" label={t(doc.dirty ? "Save changes  ⌘S" : "Save  ⌘S")} setUi={setUi} onClick={() => void doc.save(false)}>
          {doc.dirty ? <div class="absolute top-[6px] right-[6px] size-[6px] rounded-full bg-accent" /> : null}
        </IconButton>
      </div>
      <div class="h-px bg-border" />
      {tools ? (
        <div class="absolute top-[62px] left-0 right-0 flex flex-row justify-center">
          <div class={`flex ${narrow ? "flex-col" : "flex-row"} items-center gap-1 p-1 rounded-xl border border-border bg-surface shadow-md`}>
            {narrow && !reading ? <ZoomPill {...props} /> : null}
            {reading ? <ReadControls {...props} /> : <ToolPills {...props} />}
            <ModeSwitch {...props} />
          </div>
        </div>
      ) : null}
      {ui.colors && tools && !reading ? (
        <div class={`absolute ${narrow ? "top-[178px]" : "top-[110px]"} left-0 right-0 flex flex-row justify-center`}>
          <ColorPopover {...props} />
        </div>
      ) : null}
      {ui.menu ? (
        <div class="absolute top-[58px] right-2">
          <Menu {...props} />
        </div>
      ) : null}
      {ui.hint && !ui.menu && !ui.colors ? (
        <div class={`absolute ${tools ? "top-[110px]" : "top-[58px]"} left-0 right-0 flex flex-row justify-center`}>
          <div class="px-2 py-1 rounded-md bg-foreground text-background text-xs whitespace-nowrap shadow-sm">{ui.hint}</div>
        </div>
      ) : null}
    </div>
  );
}
