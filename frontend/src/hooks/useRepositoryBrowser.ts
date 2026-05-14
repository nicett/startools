import { useCallback, useEffect, useState } from "react";

import { getRepositoryDetail, listRepositories } from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type {
  RepositoryDetailPayload,
  RepositoryListInput,
  RepositoryListItem,
} from "../types";

const defaultBrowseInput: RepositoryListInput = {
  query: null,
  analysis_status: "all",
  languages: [],
  topics: [],
  archived: null,
  sort: "default",
};

type UseRepositoryBrowserInput = {
  isBrowseActive: boolean;
  runtimeUnavailableMessage: string;
  tauriRuntime: boolean;
};

export function useRepositoryBrowser({
  isBrowseActive,
  runtimeUnavailableMessage,
  tauriRuntime,
}: UseRepositoryBrowserInput) {
  const [browseInput, setBrowseInput] = useState<RepositoryListInput>(defaultBrowseInput);
  const [browseRepositories, setBrowseRepositories] = useState<RepositoryListItem[]>([]);
  const [browseTotal, setBrowseTotal] = useState(0);
  const [browseReloadVersion, setBrowseReloadVersion] = useState(0);
  const [isBrowseLoading, setIsBrowseLoading] = useState(false);
  const [browseErrorMessage, setBrowseErrorMessage] = useState<string | null>(null);
  const [detailRepository, setDetailRepository] = useState<RepositoryDetailPayload | null>(null);
  const [isDetailOpen, setIsDetailOpen] = useState(false);
  const [isDetailLoading, setIsDetailLoading] = useState(false);
  const [detailErrorMessage, setDetailErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!tauriRuntime) {
      setBrowseRepositories([]);
      setBrowseTotal(0);
      setBrowseErrorMessage(null);
      return;
    }

    if (!isBrowseActive) {
      return;
    }

    let cancelled = false;
    setIsBrowseLoading(true);
    setBrowseErrorMessage(null);

    void (async () => {
      try {
        const payload = await listRepositories(browseInput);
        if (cancelled) {
          return;
        }
        setBrowseRepositories(payload.repositories);
        setBrowseTotal(payload.total);
      } catch (error) {
        if (cancelled) {
          return;
        }
        setBrowseRepositories([]);
        setBrowseTotal(0);
        setBrowseErrorMessage(getErrorMessage(error));
      } finally {
        if (!cancelled) {
          setIsBrowseLoading(false);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [browseInput, browseReloadVersion, isBrowseActive, tauriRuntime]);

  const clearSignedInViewState = useCallback(() => {
    setBrowseRepositories([]);
    setBrowseTotal(0);
    setBrowseErrorMessage(null);
    setDetailRepository(null);
    setDetailErrorMessage(null);
    setIsDetailOpen(false);
  }, []);

  const reloadBrowseResultsIfActive = useCallback(() => {
    if (isBrowseActive) {
      setBrowseReloadVersion((version) => version + 1);
    }
  }, [isBrowseActive]);

  const loadRepositoryDetail = useCallback(
    async (repositoryId: number) => {
      setIsDetailOpen(true);
      setIsDetailLoading(true);
      setDetailErrorMessage(null);

      if (!tauriRuntime) {
        setDetailRepository(null);
        setDetailErrorMessage(runtimeUnavailableMessage);
        setIsDetailLoading(false);
        return;
      }

      try {
        const repository = await getRepositoryDetail(repositoryId);
        setDetailRepository(repository);
      } catch (error) {
        setDetailRepository(null);
        setDetailErrorMessage(getErrorMessage(error));
      } finally {
        setIsDetailLoading(false);
      }
    },
    [runtimeUnavailableMessage, tauriRuntime],
  );

  const handleBrowseInputChange = useCallback((input: RepositoryListInput) => {
    setBrowseInput(input);
  }, []);

  const handleOpenRepository = useCallback(
    (repositoryId: number) => {
      void loadRepositoryDetail(repositoryId);
    },
    [loadRepositoryDetail],
  );

  const handleBackToResults = useCallback(() => {
    setIsDetailOpen(false);
    setDetailRepository(null);
    setDetailErrorMessage(null);
  }, []);

  return {
    browseErrorMessage,
    browseRepositories,
    browseTotal,
    clearSignedInViewState,
    detailErrorMessage,
    detailRepository,
    handleBackToResults,
    handleBrowseInputChange,
    handleOpenRepository,
    isBrowseLoading,
    isDetailLoading,
    isDetailOpen,
    reloadBrowseResultsIfActive,
  };
}
