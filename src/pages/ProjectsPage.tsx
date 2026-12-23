import { useState } from "react";
import { Archive, Plus, Trash2 } from "lucide-react";
import { api } from "../lib/ipc";
import { formatMinor, parseInputToMinor } from "../lib/format";
import type { ProjectView } from "../lib/types";

interface Props {
  masked: boolean;
  projects: ProjectView[];
  onChanged: () => void;
}

export default function ProjectsPage({ masked, projects, onChanged }: Props) {
  const [name, setName] = useState("");
  const [budgetStr, setBudgetStr] = useState("");
  const [startDate, setStartDate] = useState("");
  const [endDate, setEndDate] = useState("");

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.createProject({
      name,
      budget_minor: budgetStr.trim() ? parseInputToMinor(budgetStr) : null,
      start_date: startDate || null,
      end_date: endDate || null,
      status: "active",
    });
    setName("");
    setBudgetStr("");
    setStartDate("");
    setEndDate("");
    onChanged();
  };

  const toggleArchive = async (p: ProjectView) => {
    await api.updateProject({
      id: p.id,
      name: p.name,
      budget_minor: p.budget_minor,
      start_date: p.start_date,
      end_date: p.end_date,
      status: p.status === "active" ? "archived" : "active",
    });
    onChanged();
  };

  const handleDelete = async (p: ProjectView) => {
    if (!confirm(`確定刪除專案「${p.name}」？`)) return;
    await api.deleteProject(p.id);
    onChanged();
  };

  return (
    <div className="space-y-4">
      <form
        onSubmit={handleAdd}
        className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 grid gap-3 md:grid-cols-5 items-end"
      >
        <div>
          <label className="block text-xs text-slate-500 mb-1">專案名稱</label>
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="例如：日本旅遊"
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
            required
          />
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">預算 (選填)</label>
          <input
            value={budgetStr}
            onChange={(e) => setBudgetStr(e.target.value)}
            placeholder="50000"
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
          />
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">開始日期</label>
          <input
            type="date"
            value={startDate}
            onChange={(e) => setStartDate(e.target.value)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          />
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">結束日期</label>
          <input
            type="date"
            value={endDate}
            onChange={(e) => setEndDate(e.target.value)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          />
        </div>
        <button
          type="submit"
          className="inline-flex items-center justify-center gap-1 px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium"
        >
          <Plus className="w-4 h-4" /> 新增專案
        </button>
      </form>

      <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
        {projects.map((p) => {
          const pct =
            p.budget_minor && p.budget_minor > 0
              ? Math.min(100, Math.round((p.spent_minor / p.budget_minor) * 100))
              : null;
          return (
            <div
              key={p.id}
              className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 space-y-2"
            >
              <div className="flex items-start justify-between">
                <div>
                  <p className="font-semibold text-sm">{p.name}</p>
                  <p className="text-xs text-slate-400">
                    {p.status === "archived" ? "已封存" : "進行中"}
                    {p.start_date ? ` · ${p.start_date}` : ""}
                  </p>
                </div>
                <div className="flex gap-1">
                  <button
                    onClick={() => toggleArchive(p)}
                    className="p-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-500"
                    title="封存/啟用"
                  >
                    <Archive className="w-4 h-4" />
                  </button>
                  <button
                    onClick={() => handleDelete(p)}
                    className="p-1.5 rounded-lg hover:bg-rose-50 dark:hover:bg-rose-950/40 text-rose-500"
                    title="刪除"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>
              <div className="text-xs text-slate-500 flex justify-between tabular-nums">
                <span>累計支出：{masked ? "••••" : formatMinor(p.spent_minor)}</span>
                {p.budget_minor != null && (
                  <span>預算：{masked ? "••••" : formatMinor(p.budget_minor)}</span>
                )}
              </div>
              {pct !== null && (
                <div className="h-2 rounded-full bg-slate-100 dark:bg-slate-800 overflow-hidden">
                  <div
                    className={`h-full rounded-full ${pct >= 100 ? "bg-rose-500" : pct >= 70 ? "bg-amber-500" : "bg-blue-600"}`}
                    style={{ width: `${pct}%` }}
                  />
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
