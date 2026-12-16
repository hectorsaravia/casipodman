<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { basicSetup } from "codemirror";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  HighlightStyle,
  StreamLanguage,
  syntaxHighlighting,
  foldable,
  foldEffect,
  unfoldAll,
} from "@codemirror/language";
import { openSearchPanel } from "@codemirror/search";
import { tags as t } from "@lezer/highlight";
import { json } from "@codemirror/lang-json";
import { yaml } from "@codemirror/lang-yaml";
import { dockerFile } from "@codemirror/legacy-modes/mode/dockerfile";
import type { CodeLanguage } from "@/lib/code-language";

const languages: Record<CodeLanguage, () => Extension[]> = {
  json: () => [json()],
  yaml: () => [yaml()],
  containerfile: () => [StreamLanguage.define(dockerFile)],
  text: () => [],
};

const props = withDefaults(defineProps<{ value: string; language?: CodeLanguage; readonly?: boolean }>(), {
  language: "text",
  readonly: true,
});
// En modo editable emite cada cambio (v-model:value).
const emit = defineEmits<{ (e: "update:value", v: string): void }>();

const host = ref<HTMLElement | null>(null);
let view: EditorView | null = null;

// Colores desde variables CSS (definidas en style.css para claro y oscuro).
const highlight = HighlightStyle.define([
  { tag: t.propertyName, color: "var(--syntax-key)" },
  { tag: t.string, color: "var(--syntax-string)" },
  { tag: t.number, color: "var(--syntax-number)" },
  { tag: [t.bool, t.null], color: "var(--syntax-keyword)" },
  { tag: [t.keyword, t.operatorKeyword, t.meta, t.labelName, t.typeName], color: "var(--syntax-keyword)" },
  { tag: t.invalid, color: "var(--destructive)" },
  { tag: t.comment, color: "var(--muted-foreground)", fontStyle: "italic" },
  { tag: [t.punctuation, t.separator, t.bracket], color: "var(--muted-foreground)" },
]);

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "12px", backgroundColor: "transparent", color: "var(--foreground)" },
  ".cm-scroller": { fontFamily: "var(--font-mono)", overflow: "auto" },
  ".cm-gutters": { backgroundColor: "var(--muted)", color: "var(--muted-foreground)", borderRight: "1px solid var(--border)" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "color-mix(in oklch, var(--muted) 60%, transparent)" },
  "&.cm-focused": { outline: "none" },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": {
    backgroundColor: "color-mix(in oklch, var(--ring) 35%, transparent) !important",
  },
  ".cm-cursor": { borderLeftColor: "var(--foreground)" },
  ".cm-panels": { backgroundColor: "var(--popover)", color: "var(--popover-foreground)", borderColor: "var(--border)" },
  ".cm-panel": { fontFamily: "var(--font-sans)", fontSize: "12px" },
  ".cm-panel .cm-textfield": {
    backgroundColor: "var(--background)",
    color: "var(--foreground)",
    border: "1px solid var(--input)",
    borderRadius: "calc(var(--radius) * 0.6)",
    padding: "2px 6px",
  },
  ".cm-panel .cm-button": {
    backgroundImage: "none",
    backgroundColor: "var(--secondary)",
    color: "var(--secondary-foreground)",
    border: "1px solid var(--border)",
    borderRadius: "calc(var(--radius) * 0.6)",
  },
  ".cm-panel label": { color: "var(--muted-foreground)" },
  ".cm-panel button[name=close]": { color: "var(--muted-foreground)" },
  ".cm-foldPlaceholder": { backgroundColor: "var(--muted)", border: "none", color: "var(--muted-foreground)" },
  ".cm-searchMatch": { backgroundColor: "color-mix(in oklch, var(--syntax-number) 30%, transparent)" },
});

// Textos de la interfaz de CodeMirror (buscador, plegado) en español.
const phrases = EditorState.phrases.of({
  Find: "Buscar",
  Replace: "Reemplazar",
  next: "siguiente",
  previous: "anterior",
  all: "todas",
  "match case": "mayúsculas",
  regexp: "regex",
  "by word": "palabra completa",
  replace: "reemplazar",
  "replace all": "reemplazar todo",
  close: "cerrar",
  "current match": "coincidencia actual",
  "on line": "en la línea",
  "Go to line": "Ir a la línea",
  go: "ir",
  "Folded lines": "Líneas plegadas",
  "Unfolded lines": "Líneas desplegadas",
  "Fold line": "Plegar",
  "Unfold line": "Desplegar",
  "folded code": "código plegado",
  unfold: "desplegar",
});

// Solo lectura en un Compartment: se puede cambiar sin recrear el editor.
const editability = new Compartment();
const editable = (readonly: boolean) => [EditorState.readOnly.of(readonly), EditorView.editable.of(!readonly)];

function extensions(): Extension[] {
  const lang = languages[props.language]();
  return [
    basicSetup,
    phrases,
    theme,
    syntaxHighlighting(highlight),
    editability.of(editable(props.readonly)),
    EditorView.updateListener.of((u) => {
      if (u.docChanged) emit("update:value", u.state.doc.toString());
    }),
    ...lang,
  ];
}

function create() {
  view?.destroy();
  if (!host.value) return;
  view = new EditorView({
    parent: host.value,
    state: EditorState.create({ doc: props.value, extensions: extensions() }),
  });
}

onMounted(create);
onBeforeUnmount(() => view?.destroy());
watch(() => props.language, create);
watch(
  () => props.readonly,
  (r) => view?.dispatch({ effects: editability.reconfigure(editable(r)) }),
);
watch(
  () => props.value,
  (v) => {
    if (view && v !== view.state.doc.toString()) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: v } });
    }
  },
);

defineExpose({
  foldAll: () => {
    if (!view) return;
    // Pliega cada bloque de primer nivel (la raíz queda abierta).
    const { state } = view;
    const effects = [];
    for (let n = 2; n <= state.doc.lines; n++) {
      const line = state.doc.line(n);
      const range = foldable(state, line.from, line.to);
      if (range) {
        effects.push(foldEffect.of(range));
        n = state.doc.lineAt(range.to).number;
      }
    }
    if (effects.length) view.dispatch({ effects });
  },
  unfoldAll: () => view && unfoldAll(view),
  search: () => view && openSearchPanel(view),
});
</script>

<template>
  <div ref="host" class="h-full min-h-0 overflow-hidden" />
</template>
