"""Felivium Connect desktop (Python 3 + Tk)."""
import ipaddress
from pathlib import Path
from queue import Empty, SimpleQueue
import threading
import time
import tkinter as tk
from tkinter import filedialog, ttk

import connect_client

BG, CARD, FIELD, TEXT, MUTED, BLUE, GREEN, RED = (
    "#101B2E", "#18273E", "#223652", "#EDF5FF", "#AEC4DE", "#6AB8FC", "#83E4BD", "#FFADAA"
)
PAIR_TIMEOUT = 90
POLL_DELAY = 0.7

class ConnectApp:
    def __init__(self, root, client=connect_client):
        self.root, self.client = root, client
        self.events = SimpleQueue()
        self.cancel = threading.Event()
        self.compare = threading.Event()
        self.generation = 0
        self.state = "idle"
        self.pair = self.path = None
        root.title("Felivium Connect")
        root.geometry("760x720")
        root.minsize(680, 700)
        root.configure(bg=BG)
        root.protocol("WM_DELETE_WINDOW", self.close)
        outer = tk.Frame(root, bg=BG, padx=34, pady=23)
        outer.pack(fill="both", expand=True)
        self.label(outer, "F V   /   FELIVIUM  CONNECT", fg=BLUE, bg=BG, size=12, bold=True).pack(anchor="w")
        self.label(outer, "Envie arquivos ao seu console", bg=BG, size=25, bold=True).pack(anchor="w", pady=(7, 2))
        self.label(outer, "Conecte os dois aparelhos à mesma rede. Abra o Connect no console.", bg=BG, fg=MUTED).pack(anchor="w", pady=(0, 14))

        pairing = self.card(outer, "01", "Conectar ao console")
        row = tk.Frame(pairing, bg=CARD)
        row.pack(fill="x")
        self.host = tk.StringVar()
        self.port = tk.StringVar(value="8743")
        self.host_input = self.field(row, "IP mostrado no console", self.host, 20, True)
        self.port_input = self.field(row, "Porta", self.port, 8, False)
        self.connect_button = self.button(row, "Conectar", self.connect, primary=True)
        self.connect_button.pack(side="right", anchor="s")
        self.pair_hint = self.label(pairing, "O código de comparação aparece aqui e no console.", fg=MUTED, wrap=595)
        self.pair_hint.pack(anchor="w", pady=(10, 0))
        self.code = self.label(pairing, "", fg=BLUE, size=24, bold=True)
        self.code.pack(anchor="w")
        self.confirm_button = self.button(pairing, "O código confere", self.confirm_code)
        self.confirm_button.pack(anchor="w", pady=(2, 0))
        self.confirm_button.configure(state="disabled")

        transfer = self.card(outer, "02", "Escolher e enviar")
        self.file_hint = self.label(transfer, "Nenhum arquivo escolhido.", fg=MUTED, wrap=595)
        self.file_hint.pack(anchor="w")
        controls = tk.Frame(transfer, bg=CARD)
        controls.pack(fill="x", pady=(10, 10))
        self.choose_button = self.button(controls, "Escolher arquivo…", self.choose)
        self.choose_button.pack(side="left")
        self.send_button = self.button(controls, "Enviar arquivo", self.send, primary=True)
        self.send_button.pack(side="right")
        style = ttk.Style(root)
        style.theme_use("clam")
        style.configure("Felivium.Horizontal.TProgressbar", troughcolor=FIELD, background=BLUE,
                        bordercolor=FIELD, lightcolor=BLUE, darkcolor=BLUE)
        self.progress = ttk.Progressbar(transfer, mode="determinate", maximum=100,
                                        style="Felivium.Horizontal.TProgressbar")
        self.progress.pack(fill="x")
        self.stats = self.label(transfer, "O arquivo aparecerá em Felivium → Recebidos.", fg=MUTED, wrap=595)
        self.stats.pack(anchor="w", pady=(8, 0))
        self.status = self.label(outer, "Aguardando conexão.", bg=BG, fg=MUTED, wrap=595)
        self.status.pack(anchor="w")
        for value in (self.host, self.port):
            value.trace_add("write", self.address_changed)
        self.host_input.focus_set()
        self.host_input.bind("<Return>", lambda _event: self.connect())
        self.update_controls()
        self.after_id = root.after(50, self.drain)

    @staticmethod
    def label(parent, text, *, bg=CARD, fg=TEXT, size=11, bold=False, wrap=0):
        return tk.Label(parent, text=text, bg=bg, fg=fg, wraplength=wrap, justify="left",
                        font=("Sans", size, "bold" if bold else "normal"))

    def card(self, parent, number, title):
        panel = tk.Frame(parent, bg=CARD, padx=18, pady=12)
        panel.pack(fill="x", pady=(0, 12))
        header = tk.Frame(panel, bg=CARD)
        header.pack(fill="x", pady=(0, 8))
        self.label(header, number, fg=BLUE, bold=True).pack(side="left", padx=(0, 11))
        self.label(header, title, size=15, bold=True).pack(side="left")
        return panel

    def field(self, parent, caption, variable, width, expand):
        holder = tk.Frame(parent, bg=CARD)
        holder.pack(side="left", fill="x" if expand else "none", expand=expand, padx=(0, 12))
        self.label(holder, caption, fg=MUTED, size=10).pack(anchor="w")
        entry = tk.Entry(holder, textvariable=variable, width=width, bg=FIELD, fg=TEXT,
                         highlightthickness=1, highlightbackground=FIELD, highlightcolor=BLUE,
                         relief="flat", insertbackground=TEXT, disabledbackground=FIELD,
                         disabledforeground=MUTED, font=("Sans", 12))
        entry.pack(fill="x", ipady=6)
        return entry

    @staticmethod
    def button(parent, title, callback, primary=False):
        return tk.Button(parent, text=title, command=callback, bg=BLUE if primary else FIELD,
                         fg=BG if primary else TEXT, activebackground="#B5DDFF", activeforeground=BG,
                         disabledforeground="#536C85" if primary else "#85A2BF", borderwidth=0,
                         highlightthickness=1, highlightcolor=TEXT, highlightbackground=CARD,
                         font=("Sans", 10, "bold"), padx=15, pady=7)

    def update_controls(self):
        self.connect_button.configure(state="disabled" if self.state == "sending" else "normal",
                                      text={"pairing":"Cancelar", "approved":"Reconectar"}.get(self.state, "Conectar"))
        for field in (self.host_input, self.port_input):
            field.configure(state="disabled" if self.state in ("pairing", "sending") else "normal")
        self.choose_button.configure(state="normal" if self.state == "approved" else "disabled")
        self.send_button.configure(state="normal" if self.state == "approved" and self.path else "disabled")

    def notice(self, message, color=MUTED):
        self.status.configure(text=message, fg=color)

    def reset(self):
        self.cancel.set()
        self.cancel = threading.Event()
        self.compare = threading.Event()
        self.generation += 1
        self.state = "idle"
        self.pair = self.path = None
        self.code.configure(text="")
        self.confirm_button.configure(state="disabled")
        self.pair_hint.configure(text="O código de comparação aparece aqui e no console.")
        self.file_hint.configure(text="Nenhum arquivo escolhido.")
        self.stats.configure(text="O arquivo aparecerá em Felivium → Recebidos.")
        self.progress["value"] = 0
        self.update_controls()

    def address_changed(self, *_):
        if self.state in ("pairing", "approved"):
            self.reset()
            self.notice("Endereço alterado. Conecte novamente antes de enviar.")

    def connect(self):
        if self.state == "sending":
            return
        if self.state == "pairing":
            self.reset()
            self.notice("Pareamento cancelado. Inicie uma nova conexão para tentar de novo.")
            return
        try:
            raw_host=self.host.get().strip()
            if ":" in raw_host:
                raw_host,raw_port=raw_host.split(":",1)
            else:
                raw_port=self.port.get().strip()
            host=str(ipaddress.IPv4Address(raw_host))
            port=int(raw_port)
            if not 1 <= port <= 65535:
                raise ValueError()
        except ValueError:
            self.notice("Use o endereço IP e a porta mostrados no console.", RED)
            return
        self.reset()
        self.state = "pairing"
        self.notice("Conectando ao console…")
        self.update_controls()
        g, c, compare = self.generation, self.cancel, self.compare
        threading.Thread(target=self.pair_worker, args=(g, c, compare, host, port), daemon=True).start()

    def confirm_code(self):
        if self.state != "pairing" or not self.code.cget("text"):
            return
        self.compare.set()
        self.confirm_button.configure(state="disabled")
        self.notice("Código confirmado aqui. Aguardando o console…")

    def pair_worker(self, generation, cancelled, compare, host, port):
        def report(kind, value=None):
            self.events.put((generation, kind, value))
        deadline = time.monotonic() + PAIR_TIMEOUT
        try:
            pair = self.client.begin_pair(host, port)
            if cancelled.is_set():
                return
            report("code", str(pair.code))
            confirmed_here = False
            while time.monotonic() < deadline and not cancelled.is_set():
                if compare.is_set() and not confirmed_here:
                    self.client.confirm_code(pair)
                    confirmed_here = True
                status = self.client.pair_status(pair)
                if status == "approved" and confirmed_here:
                    if time.monotonic() >= deadline or cancelled.is_set():
                        break
                    return report("approved", pair)
                if status == "rejected":
                    return report("pair_error", "Pareamento recusado no console.")
                if status not in ("pending", "approved"):
                    return report("pair_error", "Pareamento encerrado. Abra o Connect no console e tente de novo.")
                if cancelled.wait(POLL_DELAY):
                    return
            if not cancelled.is_set():
                report("pair_error", "O tempo para confirmar terminou. Conecte novamente.")
        except (TimeoutError, OSError):
            report("pair_error", "Não foi possível estabelecer a conexão. Confira a rede, o IP e a porta.")
        except Exception:
            report("pair_error", "Pareamento interrompido. Abra o Connect no console e tente de novo.")

    def choose(self):
        if self.state != "approved":
            return
        path = filedialog.askopenfilename(parent=self.root, title="Escolher arquivo para o console")
        if path:
            self.set_path(Path(path))

    def set_path(self, path):
        self.path = path
        try:
            size = self.size_text(path.stat().st_size)
        except OSError:
            self.path = None
            self.file_hint.configure(text="Nenhum arquivo escolhido.")
            self.update_controls()
            self.notice("Não foi possível ler o arquivo escolhido.", RED)
            return
        self.file_hint.configure(text=f"{path.name}   ·   {size}")
        self.progress["value"] = 0
        self.stats.configure(text="O arquivo aparecerá em Felivium → Recebidos.")
        self.notice("Arquivo escolhido. Pronto para enviar.")
        self.update_controls()

    @staticmethod
    def size_text(size):
        if size < 1024:
            return f"{size} B"
        if size < 1024 * 1024:
            return f"{size / 1024:.1f} KiB".replace(".", ",")
        return f"{size / (1024 * 1024):.1f} MiB".replace(".", ",")

    def send(self):
        if self.state != "approved" or self.path is None:
            return
        self.state = "sending"
        self.progress["value"] = 0
        self.stats.configure(text="Preparando transferência…")
        self.notice("Enviando. Mantenha o Connect aberto no console.")
        self.update_controls()
        threading.Thread(target=self.send_worker, args=(self.generation, self.pair, self.path), daemon=True).start()

    def send_worker(self, generation, pair, path):
        def report(kind, value=None):
            self.events.put((generation, kind, value))
        started, last = time.monotonic(), float("-inf")
        def progress(done, total):
            nonlocal last
            now = time.monotonic()
            if now - last >= 0.12 or done >= total:
                report("progress", (done, total, now - started))
                last = now
        try:
            result = self.client.send_file(pair, path, progress)
            report("done", result)
        except Exception:
            report("send_error", "Envio não confirmado. Confira a tela Recebidos no console antes de repetir.")

    def drain(self):
        try:
            for _ in range(200):
                g, kind, payload = self.events.get_nowait()
                if g != self.generation:
                    continue
                if kind == "code":
                    self.code.configure(text=payload)
                    self.confirm_button.configure(state="normal")
                    self.pair_hint.configure(text="Se forem iguais, confirme aqui e aperte A no console.")
                    self.notice("Compare o código com a tela física do console.")
                elif kind == "approved":
                    self.pair, self.state = payload, "approved"
                    self.pair_hint.configure(text="Conexão confirmada no console.")
                    self.notice("Console conectado. Escolha o arquivo que quer enviar.", GREEN)
                    self.update_controls()
                elif kind == "pair_error":
                    self.reset()
                    self.notice(payload, RED)
                elif kind == "progress":
                    done, total, elapsed = payload
                    percentage = max(0, min(100, done / total * 100)) if total > 0 else 0
                    self.progress["value"] = percentage
                    rate = done / max(0.001, elapsed) / 1_000_000
                    rate_text = f"{rate:.1f} MB/s".replace(".", ",")
                    self.stats.configure(text=f"{self.size_text(done)} / {self.size_text(total)}   ·   {rate_text}")
                    if total > 0 and done >= total:
                        self.notice("Arquivo enviado. Aguardando verificação pelo console…")
                elif kind == "done":
                    self.progress["value"] = 100
                    self.stats.configure(text=f"{payload['name']} · {self.size_text(payload['size'])}")
                    self.reset_connection_only()
                    self.notice("Envio verificado. No console, abra Felivium → Recebidos.", GREEN)
                elif kind == "send_error":
                    self.reset_connection_only()
                    self.notice(payload, RED)
        except Empty:
            pass
        self.after_id = self.root.after(50, self.drain)

    def reset_connection_only(self):
        self.cancel.set()
        self.generation += 1
        self.state = "idle"
        self.pair = self.path = None
        self.code.configure(text="")
        self.confirm_button.configure(state="disabled")
        self.pair_hint.configure(text="Para enviar outro arquivo, conecte novamente.")
        self.update_controls()

    def close(self):
        self.root.after_cancel(self.after_id)
        self.cancel.set()
        self.root.destroy()

def main():
    root = tk.Tk()
    ConnectApp(root)
    root.mainloop()

if __name__ == "__main__":
    main()
