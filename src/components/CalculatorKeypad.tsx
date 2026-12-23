// 快速記帳金額計算機鍵盤（數字/運算子/退格/等號）。
import { Delete } from "lucide-react";

const KEYS = [
  "7", "8", "9", "÷",
  "4", "5", "6", "×",
  "1", "2", "3", "-",
  "0", ".", "C", "+",
];

interface Props {
  onKey: (key: string) => void;
  onBackspace: () => void;
  onEquals: () => void;
}

export default function CalculatorKeypad({ onKey, onBackspace, onEquals }: Props) {
  return (
    <div className="grid grid-cols-4 gap-1.5 mt-2">
      {KEYS.map((k) => (
        <button
          type="button"
          key={k}
          onClick={() => onKey(k)}
          className="py-2 rounded-lg bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 font-medium text-sm tabular-nums"
        >
          {k}
        </button>
      ))}
      <button
        type="button"
        onClick={onBackspace}
        className="col-span-2 py-2 rounded-lg bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 flex items-center justify-center gap-1 text-sm"
      >
        <Delete className="w-4 h-4" /> 退格
      </button>
      <button
        type="button"
        onClick={onEquals}
        className="col-span-2 py-2 rounded-lg bg-blue-600 text-white hover:bg-blue-700 font-medium text-sm"
      >
        =
      </button>
    </div>
  );
}
