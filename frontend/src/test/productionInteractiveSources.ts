import wikiView from '../features/wiki/WikiView.tsx?raw';
import aiContent from '../components/AIContent.tsx?raw';
import sidebar from '../app/Sidebar.tsx?raw';
import chatTracking from '../features/chat/ChatTrackingSurface.tsx?raw';
import trackingCards from '../features/chat/WorkTrackingCards.tsx?raw';
import compass from '../features/compass/CompassView.tsx?raw';
import intro from '../features/first-run-intro/FirstRunIntro.tsx?raw';
import overlays from '../features/overlays/OverlayLayer.tsx?raw';
import notepad from '../features/notepad/NotepadView.tsx?raw';
import reports from '../features/reports/ReportsView.tsx?raw';
import search from '../features/search/SearchView.tsx?raw';
import vaultMarkdown from '../features/search/VaultMarkdown.tsx?raw';
import mcp from '../features/settings/McpConnections.tsx?raw';
import settings from '../features/settings/SettingsView.tsx?raw';
import agentProfileSettings from '../features/settings/AgentProfileSettings.tsx?raw';
import inputPluginSettings from '../features/settings/InputPluginSettings.tsx?raw';
import migration from '../features/vault-setup/MigrationRecoveryView.tsx?raw';
import vaultSetup from '../features/vault-setup/VaultSetupView.tsx?raw';
import conflictReview from '../features/workbench/ConflictReviewPanel.tsx?raw';
import inputImage from '../features/workbench/InputImageAttachment.tsx?raw';
import refinement from '../features/workbench/RefinementPanel.tsx?raw';
import stopComplete from '../features/workbench/StopAndCompleteDialog.tsx?raw';
import deleteDialog from '../features/workbench/DeleteItemDialog.tsx?raw';
import itemActions from '../features/workbench/ItemActionsMenu.tsx?raw';
import taskDetail from '../features/workbench/TaskDetail.tsx?raw';
import taskJourney from '../features/workbench/TaskJourneyGraph.tsx?raw';
import sessionQueue from '../features/workbench/SessionQueue.tsx?raw';
import taskWorkSessions from '../features/workbench/TaskWorkSessions.tsx?raw';
import workLogDistillation from '../features/workbench/WorkLogDistillation.tsx?raw';
import workbench from '../features/workbench/WorkbenchView.tsx?raw';
import knowledgeReview from '../features/workbench/KnowledgeReviewPanel.tsx?raw';
import knowledgeRevisionChat from '../features/workbench/KnowledgeRevisionChat.tsx?raw';
import referenceList from '../features/workbench/ReferenceList.tsx?raw';
import referenceAwarePreview from '../features/workbench/ReferenceAwarePreview.tsx?raw';
import referenceViewer from '../components/ReferenceViewer.tsx?raw';
import draftVersionControls from '../components/DraftVersionControls.tsx?raw';
import modalInteraction from '../features/workbench/useModalInteraction.ts?raw';
import archiveRuntime from '../../public/runtime/archive.js?raw';
import completedRuntime from '../../public/runtime/completed-workspace.js?raw';
import conflictsRuntime from '../../public/runtime/conflicts.js?raw';
import exploreRuntime from '../../public/runtime/explore.js?raw';
import foundationRuntime from '../../public/runtime/foundation.js?raw';
import jobsRuntime from '../../public/runtime/jobs.js?raw';
import manualRuntime from '../../public/runtime/manual.js?raw';
import searchRuntime from '../../public/runtime/search-settings.js?raw';
import solutionRuntime from '../../public/runtime/solution-work.js?raw';
import transitionsRuntime from '../../public/runtime/transitions.js?raw';
import trackingRuntime from '../../public/runtime/work-tracking.js?raw';
import workbenchRuntime from '../../public/runtime/workbench.js?raw';

import { InteractionCoverage } from './interactionCoverage';
import { taskInteractiveManifest } from './interactionCoverageManifest';

/** Every React source with a shipping control plus every runtime loaded by index.html. */
export const productionInteractiveSources = new Map<string, string>([
  ['frontend/src/app/Sidebar.tsx', sidebar],
  ['frontend/src/features/wiki/WikiView.tsx', wikiView],
  ['frontend/src/components/AIContent.tsx', aiContent],
  ['frontend/src/features/chat/ChatTrackingSurface.tsx', chatTracking],
  ['frontend/src/features/chat/WorkTrackingCards.tsx', trackingCards],
  ['frontend/src/features/compass/CompassView.tsx', compass],
  ['frontend/src/features/first-run-intro/FirstRunIntro.tsx', intro],
  ['frontend/src/features/overlays/OverlayLayer.tsx', overlays],
  ['frontend/src/features/notepad/NotepadView.tsx', notepad],
  ['frontend/src/features/reports/ReportsView.tsx', reports],
  ['frontend/src/features/search/SearchView.tsx', search],
  ['frontend/src/features/search/VaultMarkdown.tsx', vaultMarkdown],
  ['frontend/src/features/settings/McpConnections.tsx', mcp],
  ['frontend/src/features/settings/SettingsView.tsx', settings],
  ['frontend/src/features/settings/AgentProfileSettings.tsx', agentProfileSettings],
  ['frontend/src/features/settings/InputPluginSettings.tsx', inputPluginSettings],
  ['frontend/src/features/vault-setup/MigrationRecoveryView.tsx', migration],
  ['frontend/src/features/vault-setup/VaultSetupView.tsx', vaultSetup],
  ['frontend/src/features/workbench/ConflictReviewPanel.tsx', conflictReview],
  ['frontend/src/features/workbench/InputImageAttachment.tsx', inputImage],
  ['frontend/src/features/workbench/RefinementPanel.tsx', refinement],
  ['frontend/src/features/workbench/ItemActionsMenu.tsx', itemActions],
  ['frontend/src/features/workbench/TaskDetail.tsx', taskDetail],
  ['frontend/src/features/workbench/TaskJourneyGraph.tsx', taskJourney],
  ['frontend/src/features/workbench/TaskWorkSessions.tsx', taskWorkSessions],
  ['frontend/src/features/workbench/SessionQueue.tsx', sessionQueue],
  ['frontend/src/features/workbench/WorkLogDistillation.tsx', workLogDistillation],
  ['frontend/src/features/workbench/DeleteItemDialog.tsx', deleteDialog],
  ['frontend/src/features/workbench/StopAndCompleteDialog.tsx', stopComplete],
  ['frontend/src/features/workbench/WorkbenchView.tsx', workbench],
  ['frontend/src/features/workbench/KnowledgeReviewPanel.tsx', knowledgeReview],
  ['frontend/src/features/workbench/KnowledgeRevisionChat.tsx', knowledgeRevisionChat],
  ['frontend/src/features/workbench/ReferenceList.tsx', referenceList],
  ['frontend/src/features/workbench/ReferenceAwarePreview.tsx', referenceAwarePreview],
  ['frontend/src/components/ReferenceViewer.tsx', referenceViewer],
  ['frontend/src/components/DraftVersionControls.tsx', draftVersionControls],
  ['frontend/src/features/workbench/useModalInteraction.ts', modalInteraction],
  ['frontend/public/runtime/archive.js', archiveRuntime],
  ['frontend/public/runtime/completed-workspace.js', completedRuntime],
  ['frontend/public/runtime/conflicts.js', conflictsRuntime],
  ['frontend/public/runtime/explore.js', exploreRuntime],
  ['frontend/public/runtime/foundation.js', foundationRuntime],
  ['frontend/public/runtime/jobs.js', jobsRuntime],
  ['frontend/public/runtime/manual.js', manualRuntime],
  ['frontend/public/runtime/search-settings.js', searchRuntime],
  ['frontend/public/runtime/solution-work.js', solutionRuntime],
  ['frontend/public/runtime/transitions.js', transitionsRuntime],
  ['frontend/public/runtime/work-tracking.js', trackingRuntime],
  ['frontend/public/runtime/workbench.js', workbenchRuntime],
]);

export function createInteractionCoverage() {
  return new InteractionCoverage(taskInteractiveManifest, productionInteractiveSources);
}
