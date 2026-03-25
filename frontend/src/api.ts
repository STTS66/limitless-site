import type {
  BootstrapResponse,
  ChatDetail,
  ChatSummary,
  UserSettings
} from "./types";

type ChatEnvelope = {
  chat: ChatDetail;
};

type JsonOptions = RequestInit & {
  token?: string;
};

async function requestJson<T>(path: string, options: JsonOptions = {}): Promise<T> {
  const headers = new Headers(options.headers);
  headers.set("Content-Type", "application/json");

  if (options.token) {
    headers.set("Authorization", `Bearer ${options.token}`);
  }

  let response: Response;

  try {
    response = await fetch(path, {
      ...options,
      headers
    });
  } catch {
    throw new Error("Backend не запущен. Поднимите сервер на http://127.0.0.1:8787.");
  }

  const isJson = response.headers.get("content-type")?.includes("application/json");
  const payload = isJson ? await response.json() : null;

  if (!response.ok) {
    const message =
      payload && typeof payload.error === "string"
        ? payload.error
        : "Не удалось выполнить запрос.";
    throw new Error(message);
  }

  return payload as T;
}

export const api = {
  validateToken(token: string) {
    return requestJson<{ ok: boolean }>("/api/auth/validate", {
      method: "POST",
      body: JSON.stringify({ token })
    });
  },

  bootstrap(token: string) {
    return requestJson<BootstrapResponse>("/api/bootstrap", { token });
  },

  listChats(token: string) {
    return requestJson<ChatSummary[]>("/api/chats", { token });
  },

  createChat(token: string, title?: string) {
    return requestJson<ChatEnvelope>("/api/chats", {
      method: "POST",
      token,
      body: JSON.stringify({ title })
    });
  },

  getChat(token: string, chatId: string) {
    return requestJson<ChatEnvelope>(`/api/chats/${chatId}`, { token });
  },

  sendMessage(token: string, chatId: string, message: string) {
    return requestJson<ChatEnvelope>(`/api/chats/${chatId}/messages`, {
      method: "POST",
      token,
      body: JSON.stringify({ message })
    });
  },

  getSettings(token: string) {
    return requestJson<UserSettings>("/api/settings", { token });
  },

  updateSettings(token: string, settings: Pick<UserSettings, "geminiApiKey" | "model">) {
    return requestJson<UserSettings>("/api/settings", {
      method: "PUT",
      token,
      body: JSON.stringify(settings)
    });
  }
};
