"use client";

import { useEffect, useState } from "react";
import { useMixerStore } from "../store/mixerStore";

export function ScenesPanel() {
  const open = useMixerStore((s) => s.scenesPanelOpen);
  const setOpen = useMixerStore((s) => s.setScenesPanelOpen);
  const scenes = useMixerStore((s) => s.scenes);
  const snapshots = useMixerStore((s) => s.snapshots);
  const refreshScenes = useMixerStore((s) => s.refreshScenes);
  const refreshSnapshots = useMixerStore((s) => s.refreshSnapshots);
  const saveScene = useMixerStore((s) => s.saveScene);
  const loadScene = useMixerStore((s) => s.loadScene);
  const renameScene = useMixerStore((s) => s.renameScene);
  const deleteScene = useMixerStore((s) => s.deleteScene);
  const saveSnapshot = useMixerStore((s) => s.saveSnapshot);
  const loadSnapshot = useMixerStore((s) => s.loadSnapshot);
  const renameSnapshot = useMixerStore((s) => s.renameSnapshot);
  const deleteSnapshot = useMixerStore((s) => s.deleteSnapshot);

  const [newSceneName, setNewSceneName] = useState("");
  const [newSnapshotName, setNewSnapshotName] = useState("");

  useEffect(() => {
    if (open) {
      void refreshScenes();
      void refreshSnapshots();
    }
  }, [open, refreshScenes, refreshSnapshots]);

  if (!open) return null;

  return (
    <div className="edit-overlay" onClick={() => setOpen(false)}>
      <div className="edit-panel" onClick={(e) => e.stopPropagation()}>
        <div className="edit-panel-header">
          <strong>Scenes / Snapshots</strong>
          <button className="remove-btn" onClick={() => setOpen(false)}>
            ✕ fechar
          </button>
        </div>

        <div className="edit-columns">
          <div className="edit-column">
            <h4>SHOWS (configuração completa)</h4>
            <div className="scene-new-row">
              <input
                className="scene-name-input"
                placeholder="Nome da nova scene..."
                value={newSceneName}
                onChange={(e) => setNewSceneName(e.target.value)}
              />
              <button
                className="topbar-btn"
                onClick={() => {
                  if (!newSceneName.trim()) return;
                  void saveScene(newSceneName.trim());
                  setNewSceneName("");
                }}
              >
                + Salvar
              </button>
            </div>
            {scenes.length === 0 && <p style={{ fontSize: 12, color: "#666" }}>Nenhuma scene salva.</p>}
            {scenes.map((s) => (
              <div className="scene-row" key={s.id}>
                <span title={s.name}>{s.name}</span>
                <div className="scene-row-actions">
                  <button className="topbar-btn" onClick={() => loadScene(s.id)}>
                    Carregar
                  </button>
                  <button
                    className="topbar-btn"
                    onClick={() => {
                      const name = prompt("Novo nome da scene:", s.name);
                      if (name) void renameScene(s.id, name);
                    }}
                  >
                    Renomear
                  </button>
                  <button className="topbar-btn" onClick={() => void deleteScene(s.id)}>
                    Excluir
                  </button>
                </div>
              </div>
            ))}
          </div>

          <div className="edit-column">
            <h4>SNAPSHOTS (estado rápido)</h4>
            <div className="scene-new-row">
              <input
                className="scene-name-input"
                placeholder="Nome do novo snapshot..."
                value={newSnapshotName}
                onChange={(e) => setNewSnapshotName(e.target.value)}
              />
              <button
                className="topbar-btn"
                onClick={() => {
                  if (!newSnapshotName.trim()) return;
                  void saveSnapshot(newSnapshotName.trim());
                  setNewSnapshotName("");
                }}
              >
                + Salvar
              </button>
            </div>
            {snapshots.length === 0 && <p style={{ fontSize: 12, color: "#666" }}>Nenhum snapshot salvo.</p>}
            {snapshots.map((s) => (
              <div className="scene-row" key={s.id}>
                <span title={s.name}>{s.name}</span>
                <div className="scene-row-actions">
                  <button className="topbar-btn" onClick={() => loadSnapshot(s.id)}>
                    Carregar
                  </button>
                  <button
                    className="topbar-btn"
                    onClick={() => {
                      const name = prompt("Novo nome do snapshot:", s.name);
                      if (name) void renameSnapshot(s.id, name);
                    }}
                  >
                    Renomear
                  </button>
                  <button className="topbar-btn" onClick={() => void deleteSnapshot(s.id)}>
                    Excluir
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
