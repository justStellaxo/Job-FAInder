__all__ = ["app", "create_app"]


def create_app():
    from jobfinder_api.app import create_app as _create_app

    return _create_app()


def __getattr__(name: str):
    if name == "app":
        from jobfinder_api.main import app

        return app
    raise AttributeError(name)
