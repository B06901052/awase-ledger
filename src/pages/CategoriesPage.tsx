import { useState } from "react";
import { Pencil, Plus, Trash2 } from "lucide-react";
import { api } from "../lib/ipc";
import type { CategoryKind, CategoryView } from "../lib/types";

interface Props {
  categories: CategoryView[];
  onChanged: () => void;
}

export default function CategoriesPage({ categories, onChanged }: Props) {
  const [kind, setKind] = useState<CategoryKind>("expense");
  const [parentId, setParentId] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const parents = categories.filter((c) => c.kind === kind && !c.parent_id);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      await api.createCategory({ kind, parent_id: parentId || null, name });
      setName("");
      onChanged();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRename = async (c: CategoryView) => {
    const next = prompt(`重新命名分類「${c.name}」：`, c.name);
    if (!next || !next.trim() || next.trim() === c.name) return;
    try {
      await api.updateCategory({
        id: c.id,
        parent_id: c.parent_id,
        kind: c.kind,
        name: next.trim(),
        icon: c.icon,
        color: c.color,
        sort_order: c.sort_order,
      });
      onChanged();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleDelete = async (c: CategoryView) => {
    if (!confirm(`確定刪除分類「${c.name}」？`)) return;
    try {
      await api.deleteCategory(c.id);
      onChanged();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="space-y-4">
      <form
        onSubmit={handleAdd}
        className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 flex flex-wrap gap-2 items-end"
      >
        <select
          value={kind}
          onChange={(e) => {
            setKind(e.target.value as CategoryKind);
            setParentId("");
          }}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="expense">支出</option>
          <option value="income">收入</option>
        </select>
        <select
          value={parentId}
          onChange={(e) => setParentId(e.target.value)}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="">建立為主分類</option>
          {parents.map((p) => (
            <option key={p.id} value={p.id}>
              子分類於：{p.name}
            </option>
          ))}
        </select>
        <input
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="分類名稱"
          className="flex-1 min-w-[160px] px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          required
        />
        <button
          type="submit"
          className="inline-flex items-center gap-1 px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium"
        >
          <Plus className="w-4 h-4" /> 新增分類
        </button>
      </form>

      {error && (
        <p className="text-xs text-rose-600 bg-rose-50 dark:bg-rose-950/40 px-3 py-2 rounded-xl">
          {error}
        </p>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        {(["expense", "income"] as CategoryKind[]).map((k) => {
          const roots = categories.filter((c) => c.kind === k && !c.parent_id);
          return (
            <div
              key={k}
              className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 space-y-3"
            >
              <h3 className="text-sm font-semibold">{k === "expense" ? "支出分類" : "收入分類"}</h3>
              {roots.map((root) => {
                const kids = categories.filter((c) => c.parent_id === root.id);
                return (
                  <div key={root.id} className="border border-slate-100 dark:border-slate-800 rounded-xl p-3">
                    <div className="flex items-center justify-between">
                      <span className="font-medium text-sm">{root.name}</span>
                      <div className="flex gap-1">
                        <button
                          onClick={() => handleRename(root)}
                          className="p-1 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800 rounded"
                          title="改名"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          onClick={() => handleDelete(root)}
                          className="p-1 text-rose-500 hover:bg-rose-50 dark:hover:bg-rose-950/40 rounded"
                          title="刪除"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                    {kids.length > 0 && (
                      <div className="flex flex-wrap gap-1.5 mt-2">
                        {kids.map((kid) => (
                          <span
                            key={kid.id}
                            className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-slate-100 dark:bg-slate-800 text-xs"
                          >
                            <button onClick={() => handleRename(kid)} title="點擊改名">
                              {kid.name}
                            </button>
                            <button
                              onClick={() => handleDelete(kid)}
                              className="text-slate-400 hover:text-rose-500"
                              title="刪除子分類"
                            >
                              ×
                            </button>
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          );
        })}
      </div>
    </div>
  );
}
