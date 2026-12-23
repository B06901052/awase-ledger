export const ACCOUNT_TYPE_LABELS: Record<string, string> = {
  cash: "現金",
  bank: "銀行帳戶",
  credit_card: "信用卡",
  stored_value: "儲值卡 / 電子支付",
  investment: "證券投資 (保留)",
  liability: "負債 / 貸款",
};

export const CURRENCY_OPTIONS = ["TWD", "JPY", "USD", "EUR", "CNY", "HKD", "KRW"];

export function todayIso(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function currentYearMonth(): string {
  return todayIso().slice(0, 7);
}

/** 依整數最小單位 (minor unit = 元 × 100) 格式化顯示 */
export function formatMinor(minor: number, currency = "TWD", showSign = false): string {
  const isNeg = minor < 0;
  const abs = Math.abs(minor);
  const intPart = Math.floor(abs / 100);
  const fracPart = abs % 100;
  const formattedInt = intPart.toLocaleString("zh-TW");
  const numStr = fracPart === 0 ? formattedInt : `${formattedInt}.${String(fracPart).padStart(2, "0")}`;
  const sign = isNeg ? "-" : showSign && minor > 0 ? "+" : "";
  const prefix = currency === "TWD" ? "NT$" : currency;
  return `${sign}${prefix} ${numStr}`;
}

/** 將輸入金額字串 (如 "123.5") 轉為整數最小單位 (12350) */
export function parseInputToMinor(input: string): number | null {
  const cleaned = input.replace(/,/g, "").trim();
  if (!cleaned) return null;
  if (!/^-?\d+(\.\d{1,2})?$/.test(cleaned)) return null;
  const neg = cleaned.startsWith("-");
  const unsigned = neg ? cleaned.slice(1) : cleaned;
  const [iStr, fStr = ""] = unsigned.split(".");
  const val = Number(iStr) * 100 + Number(fStr.padEnd(2, "0"));
  return neg ? -val : val;
}

export function minorToInput(minor: number | null | undefined): string {
  if (minor == null) return "";
  const neg = minor < 0;
  const abs = Math.abs(minor);
  const i = Math.floor(abs / 100);
  const f = abs % 100;
  const s = f === 0 ? String(i) : `${i}.${String(f).padStart(2, "0").replace(/0$/, "")}`;
  return neg ? `-${s}` : s;
}

/** 安全的四則運算式求值（不使用 eval） */
export function evalSimpleExpr(raw: string): number | null {
  const expr = raw.replace(/×/g, "*").replace(/÷/g, "/").replace(/\s+/g, "");
  if (!expr) return null;
  const tokens = expr.match(/(\d+(\.\d+)?|[+\-*/()])/g);
  if (!tokens || tokens.join("") !== expr) return null;

  let pos = 0;
  const parseExpr = (): number | null => {
    let left = parseTerm();
    if (left === null) return null;
    while (pos < tokens.length && (tokens[pos] === "+" || tokens[pos] === "-")) {
      const op = tokens[pos++];
      const right = parseTerm();
      if (right === null) return null;
      left = op === "+" ? left + right : left - right;
    }
    return left;
  };
  const parseTerm = (): number | null => {
    let left = parseFactor();
    if (left === null) return null;
    while (pos < tokens.length && (tokens[pos] === "*" || tokens[pos] === "/")) {
      const op = tokens[pos++];
      const right = parseFactor();
      if (right === null) return null;
      if (op === "/") {
        if (right === 0) return null;
        left /= right;
      } else {
        left *= right;
      }
    }
    return left;
  };
  const parseFactor = (): number | null => {
    const t = tokens[pos];
    if (!t) return null;
    if (t === "+" || t === "-") {
      pos++;
      const v = parseFactor();
      return v === null ? null : t === "-" ? -v : v;
    }
    if (t === "(") {
      pos++;
      const v = parseExpr();
      if (v === null || tokens[pos] !== ")") return null;
      pos++;
      return v;
    }
    const n = Number(t);
    if (!Number.isFinite(n)) return null;
    pos++;
    return n;
  };
  const res = parseExpr();
  if (res === null || pos !== tokens.length || !Number.isFinite(res)) return null;
  return Math.round(res * 100);
}
