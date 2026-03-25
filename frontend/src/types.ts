export type ChatMessage = {
  id: number;
  role: string;
  content: string;
  createdAt: string;
};

export type ChatSummary = {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
};

export type ChatDetail = ChatSummary & {
  messages: ChatMessage[];
};

export type UserSettings = {
  geminiApiKey: string;
  model: string;
  configured: boolean;
};

export type BootstrapResponse = {
  chats: ChatSummary[];
  activeChat: ChatDetail | null;
  settings: UserSettings;
};
