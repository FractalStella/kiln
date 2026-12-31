FROM python:3.12-slim
WORKDIR /app
ENV PYTHONUNBUFFERED=1 BOARDS_DB=/app/data/boards.db BOARDS_LISTEN=0.0.0.0
COPY boards.py .
COPY static ./static
CMD ["python", "boards.py"]
