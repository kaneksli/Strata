const BODY =
  "M130 10 C60 10 30 70 30 150 L30 250 C30 320 70 350 130 350 C190 350 230 320 230 250 L230 150 C230 70 200 10 130 10 Z";

interface Props {
  selected: string | null;
  onSelect: (id: string) => void;
  here: Set<string>;
  elsewhere: Set<string>;
  color: string;
}

export function MouseSvg({ selected, onSelect, here, elsewhere, color }: Props) {
  const cls = (id: string) => "zone" + (selected === id ? " sel" : "");
  const mark = (id: string, cx: number, cy: number) =>
    here.has(id) ? (
      <circle cx={cx} cy={cy} r={4} fill={color} />
    ) : elsewhere.has(id) ? (
      <circle cx={cx} cy={cy} r={3.5} fill="none" stroke="var(--muted)" />
    ) : null;

  return (
    <svg viewBox="-90 0 440 360" className="mouse" role="group" aria-label="Схема мыши">
      <defs>
        <clipPath id="mouse-body">
          <path d={BODY} />
        </clipPath>
      </defs>
      <path d={BODY} className="mbody" />
      <g clipPath="url(#mouse-body)">
        <g className={cls("MouseLeft")} onClick={() => onSelect("MouseLeft")}>
          <title>MouseLeft</title>
          <rect x={0} y={0} width={129} height={170} />
        </g>
        <g className={cls("MouseRight")} onClick={() => onSelect("MouseRight")}>
          <title>MouseRight</title>
          <rect x={131} y={0} width={129} height={170} />
        </g>
      </g>
      <g className={cls("MouseMiddle")} onClick={() => onSelect("MouseMiddle")}>
        <title>MouseMiddle</title>
        <rect x={117} y={46} width={26} height={56} rx={13} />
      </g>
      <g className={cls("MouseSide1")} onClick={() => onSelect("MouseSide1")}>
        <title>MouseSide1</title>
        <rect x={14} y={176} width={16} height={38} rx={5} />
      </g>
      <g className={cls("MouseSide2")} onClick={() => onSelect("MouseSide2")}>
        <title>MouseSide2</title>
        <rect x={14} y={220} width={16} height={38} rx={5} />
      </g>
      <text className="mlabel" x={65} y={90}>ЛКМ</text>
      <text className="mlabel" x={195} y={90}>ПКМ</text>
      <text className="mlabel" x={130} y={126}>колесо</text>
      <text className="mlabel end" x={4} y={199}>назад</text>
      <text className="mlabel end" x={4} y={243}>вперёд</text>
      {mark("MouseLeft", 100, 30)}
      {mark("MouseRight", 160, 30)}
      {mark("MouseMiddle", 130, 40)}
      {mark("MouseSide1", 22, 170)}
      {mark("MouseSide2", 22, 214)}
    </svg>
  );
}
