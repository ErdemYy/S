// Phase 15 — Assistant strings for the AI task tools (pure data: shared by the main window and the Island, which
// does not load the main dictionaries). tr + en together.
export const ORCH_ASL_TR: Record<string, string> = {
  "asl.a.aiTasks": "S'nin AI görevleri", "asl.a.aiTaskDraft": "Bu AI görevi TASLAĞI onayınla oluşturulur (çalıştırmak ayrı bir onaydır):", "asl.a.aiTaskCancel": "Bu AI görevi onayınla iptal edilir:",
  "asl.l.aiTasks": "AI Task Studio'da aç", "asl.r.aiTasks": "AI görevi", "asl.r.taskType": "Görev türü", "asl.r.access": "Erişim",
  "asl.w.aiDraftOnly": "Onay yalnız taslağı oluşturur. Görev, AI Task Studio'da tam istemi ve erişimi gösteren planı onaylayana dek çalışmaz.",
  "asl.w.aiUsage": "Çalıştırıldığında sağlayıcı hesabının kullanım limitini tüketir.", "asl.w.aiCancelGraceful": "Kuyruktaki görev hiç başlamaz; çalışan göreve Ctrl+C gönderilir.",
  "asl.act.aiTaskDraft": "Taslak oluşturuldu", "asl.act.aiTaskCancel": "İptal istendi",
  "asl.plan.draft_ai_task": "AI görevi taslağı", "asl.plan.cancel_ai_task": "AI görevini iptal et", "asl.a.need.provider": "Hangi sağlayıcı? Bir görev taslağı tek sağlayıcı içindir:",
  "ot.st.draft": "Taslak", "ot.st.awaitingApproval": "Onay bekliyor", "ot.st.queued": "Kuyrukta", "ot.st.preparingWorkspace": "Çalışma alanı hazırlanıyor", "ot.st.starting": "Başlıyor", "ot.st.running": "Çalışıyor", "ot.st.waitingForUser": "Seni bekliyor", "ot.st.waitingForDependency": "Bağımlılık bekliyor", "ot.st.completed": "Tamamlandı", "ot.st.failed": "Başarısız", "ot.st.cancelled": "İptal edildi", "ot.st.interrupted": "Yarıda kaldı", "ot.st.unknown": "Bilinmiyor",
  "ot.ty.codeReview": "Kod incelemesi", "ot.ty.research": "Araştırma", "ot.ty.documentation": "Dokümantasyon", "ot.ty.frontend": "Ön yüz", "ot.ty.backend": "Arka uç", "ot.ty.testing": "Test", "ot.ty.securityReview": "Güvenlik incelemesi", "ot.ty.gameDev": "Oyun geliştirme", "ot.ty.design": "Tasarım", "ot.ty.general": "Genel",
  "ot.sc.readOnly": "Salt okunur",
};
export const ORCH_ASL_EN: Record<string, string> = {
  "asl.a.aiTasks": "S's AI tasks", "asl.a.aiTaskDraft": "This AI task DRAFT is created with your approval (running it is a separate approval):", "asl.a.aiTaskCancel": "This AI task is cancelled with your approval:",
  "asl.l.aiTasks": "Open in the AI Task Studio", "asl.r.aiTasks": "AI tasks", "asl.r.taskType": "Task type", "asl.r.access": "Access",
  "asl.w.aiDraftOnly": "Approving only creates the draft. The task does not run until you approve the plan in the AI Task Studio, which shows the exact prompt and access.",
  "asl.w.aiUsage": "When it runs it uses your provider account's limits.", "asl.w.aiCancelGraceful": "A queued task never starts; a running task gets Ctrl+C.",
  "asl.act.aiTaskDraft": "Draft created", "asl.act.aiTaskCancel": "Cancel requested",
  "asl.plan.draft_ai_task": "AI task draft", "asl.plan.cancel_ai_task": "Cancel the AI task", "asl.a.need.provider": "Which provider? A task draft is for one provider:",
  "ot.st.draft": "Draft", "ot.st.awaitingApproval": "Awaiting approval", "ot.st.queued": "Queued", "ot.st.preparingWorkspace": "Preparing workspace", "ot.st.starting": "Starting", "ot.st.running": "Running", "ot.st.waitingForUser": "Waiting for you", "ot.st.waitingForDependency": "Waiting for dependency", "ot.st.completed": "Completed", "ot.st.failed": "Failed", "ot.st.cancelled": "Cancelled", "ot.st.interrupted": "Interrupted", "ot.st.unknown": "Unknown",
  "ot.ty.codeReview": "Code review", "ot.ty.research": "Research", "ot.ty.documentation": "Documentation", "ot.ty.frontend": "Frontend", "ot.ty.backend": "Backend", "ot.ty.testing": "Testing", "ot.ty.securityReview": "Security review", "ot.ty.gameDev": "Game development", "ot.ty.design": "Design", "ot.ty.general": "General",
  "ot.sc.readOnly": "Read-only",
};
