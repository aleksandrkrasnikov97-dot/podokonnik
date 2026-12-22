import { evalSanboxed, type SanboxedEval } from "libs/ui/svelte/utils/sandbox";
import { is, nullish, shape } from "libs/ui/check.ts";

const COMPONENT_KEY = "@component";

export enum ObjectComponentKind {
  Plain = "Plain",
  PlainList = "PlainList",

  Icon = "Icon",
  AppIcon = "AppIcon",
  Image = "Image",
  Button = "Button",
  Group = "Group",
}

// Подоконник 6.1.4: проверка полей — своя (check.ts); библиотека zod ради этих пяти форм весила треть всей панели
export interface EvaluatedReactIconProps {
  name: string;
}
const EvaluatedReactIconPropsSchema = shape<EvaluatedReactIconProps>({ name: is.string });

export interface EvaluatedAppIconProps {
  path?: string | null;
  umid?: string | null;
}
const EvaluatedAppIconPropsSchema = shape<EvaluatedAppIconProps>({
  path: nullish(is.string),
  umid: nullish(is.string),
});

export interface EvaluatedImageProps {
  url?: string | null;
  path?: string | null;
  /** change it to force the image to be reloaded (e.g. when the file is overwritten in place) */
  version?: string | number | null;
  /** use the image as alpha mask tinted with the text color (single color glyphs) */
  isMask?: boolean | null;
}
const EvaluatedImagePropsSchema = shape<EvaluatedImageProps>({
  url: nullish(is.string),
  path: nullish(is.string),
  version: nullish((v) => is.string(v) || is.number(v)),
  isMask: nullish(is.boolean),
});

export interface EvaluatedGroupProps {
  style: Record<string, any>;
  content?: unknown;
}
const EvaluatedGroupPropsSchema = shape<EvaluatedGroupProps>({ style: is.record, content: is.any }, () => ({ style: {} }));

export interface EvaluatedButtonProps extends EvaluatedGroupProps {
  tooltip?: string | null;
  onClick?: string | null;
  onDoubleClick?: string | null;
  onAuxClick?: string | null;
  onContextMenu?: string | null;
}
const EvaluatedButtonPropsSchema = shape<EvaluatedButtonProps>(
  {
    style: is.record,
    content: is.any,
    tooltip: nullish(is.string),
    onClick: nullish(is.string),
    onDoubleClick: nullish(is.string),
    onAuxClick: nullish(is.string),
    onContextMenu: nullish(is.string),
  },
  () => ({ style: {} }),
);

type ParsedComponent =
  | { kind: ObjectComponentKind.Plain; value: string }
  | { kind: ObjectComponentKind.PlainList; value: unknown[] }
  | { kind: ObjectComponentKind.Icon; props: EvaluatedReactIconProps }
  | { kind: ObjectComponentKind.Icon; props: EvaluatedReactIconProps }
  | { kind: ObjectComponentKind.AppIcon; props: EvaluatedAppIconProps }
  | { kind: ObjectComponentKind.Image; props: EvaluatedImageProps }
  | { kind: ObjectComponentKind.Button; props: EvaluatedButtonProps }
  | { kind: ObjectComponentKind.Group; props: EvaluatedGroupProps };

export function parseComponent(value: unknown): ParsedComponent | null {
  if (
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean" ||
    typeof value === "bigint"
  ) {
    return {
      kind: ObjectComponentKind.Plain,
      value: String(value),
    };
  }

  if (typeof value !== "object" || value === null) return null;

  if (Array.isArray(value)) {
    return {
      kind: ObjectComponentKind.PlainList,
      value: value,
    };
  }

  if (!(COMPONENT_KEY in value)) return null;
  const obj = value as { [COMPONENT_KEY]: unknown; props?: unknown };

  switch (obj[COMPONENT_KEY]) {
    case ObjectComponentKind.Icon:
      return {
        kind: ObjectComponentKind.Icon,
        props: EvaluatedReactIconPropsSchema.parse(obj.props),
      };
    case ObjectComponentKind.AppIcon:
      return {
        kind: ObjectComponentKind.AppIcon,
        props: EvaluatedAppIconPropsSchema.parse(obj.props),
      };
    case ObjectComponentKind.Image:
      return { kind: ObjectComponentKind.Image, props: EvaluatedImagePropsSchema.parse(obj.props) };
    case ObjectComponentKind.Button:
      return {
        kind: ObjectComponentKind.Button,
        props: EvaluatedButtonPropsSchema.parse(obj.props),
      };
    case ObjectComponentKind.Group:
      return { kind: ObjectComponentKind.Group, props: EvaluatedGroupPropsSchema.parse(obj.props) };
    default:
      return null;
  }
}

const ComponentCreatorScope = {
  // legacy function, was not removed for backguard compatibility
  icon: (arg1?: unknown) => ({
    [COMPONENT_KEY]: ObjectComponentKind.Icon,
    props: EvaluatedReactIconPropsSchema.parse({ name: arg1 }),
  }),
  Icon: (arg: unknown) => ({
    [COMPONENT_KEY]: ObjectComponentKind.Icon,
    props: EvaluatedReactIconPropsSchema.parse(arg),
  }),
  AppIcon: (arg: unknown) => ({
    [COMPONENT_KEY]: ObjectComponentKind.AppIcon,
    props: EvaluatedAppIconPropsSchema.parse(arg),
  }),
  Image: (arg: unknown) => ({
    [COMPONENT_KEY]: ObjectComponentKind.Image,
    props: EvaluatedImagePropsSchema.parse(arg),
  }),
  Button: (arg: unknown) => ({
    [COMPONENT_KEY]: ObjectComponentKind.Button,
    props: EvaluatedButtonPropsSchema.parse(arg),
  }),
  Group: (arg: unknown) => ({
    [COMPONENT_KEY]: ObjectComponentKind.Group,
    props: EvaluatedGroupPropsSchema.parse(arg),
  }),
};

export function evalComponentSandboxed(
  executor: SanboxedEval | null,
  scope: Record<string, any>,
): unknown {
  return evalSanboxed(executor, { ...scope, ...ComponentCreatorScope });
}
